use std::{
    error::Error,
    io,
    time::{Duration, Instant},
};

use reqwest::{
    Client, Method, Request, Response, Url,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue},
};
use serde::{Deserialize, Serialize};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const BODY_LIMIT: usize = 5 * 1024 * 1024;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

impl From<HttpMethod> for Method {
    fn from(method: HttpMethod) -> Self {
        match method {
            HttpMethod::Get => Self::GET,
            HttpMethod::Post => Self::POST,
            HttpMethod::Put => Self::PUT,
            HttpMethod::Patch => Self::PATCH,
            HttpMethod::Delete => Self::DELETE,
            HttpMethod::Head => Self::HEAD,
            HttpMethod::Options => Self::OPTIONS,
        }
    }
}

#[derive(Deserialize)]
struct Row {
    enabled: bool,
    key: String,
    value: String,
}

impl Row {
    fn is_active(&self) -> bool {
        self.enabled && !(self.key.trim().is_empty() && self.value.trim().is_empty())
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Auth {
    None,
    Bearer { token: String },
    Basic { username: String, password: String },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum RequestBody {
    None,
    Json { value: String },
    Text { value: String },
}

#[derive(Deserialize)]
pub(crate) struct HttpRequest {
    method: HttpMethod,
    url: String,
    params: Vec<Row>,
    headers: Vec<Row>,
    auth: Auth,
    body: RequestBody,
}

#[derive(Serialize)]
struct ResponseHeader {
    name: String,
    value: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum BodyKind {
    Text,
    Binary,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HttpResponse {
    status: u16,
    reason: Option<&'static str>,
    headers: Vec<ResponseHeader>,
    elapsed_ms: u64,
    captured_bytes: usize,
    truncated: bool,
    body_text: Option<String>,
    body_kind: BodyKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum ErrorKind {
    Validation,
    Timeout,
    Network,
    Tls,
    Response,
}

#[derive(Debug, Serialize)]
pub(crate) struct RequestError {
    kind: ErrorKind,
    message: &'static str,
}

impl RequestError {
    fn validation(message: &'static str) -> Self {
        Self {
            kind: ErrorKind::Validation,
            message,
        }
    }

    fn transport(error: reqwest::Error, reading_body: bool) -> Self {
        let (kind, message) = if error.is_timeout() {
            (ErrorKind::Timeout, "The request timed out.")
        } else if contains_tls_error(&error) {
            (
                ErrorKind::Tls,
                "The TLS connection or certificate verification failed.",
            )
        } else if reading_body {
            (ErrorKind::Response, "The response body could not be read.")
        } else {
            (ErrorKind::Network, "The request could not be completed.")
        };
        Self { kind, message }
    }
}

fn contains_tls_error(mut error: &(dyn Error + 'static)) -> bool {
    loop {
        if error.is::<rustls::Error>() {
            return true;
        }
        // std::io::Error can skip its wrapped error when returning source().
        let source = error
            .downcast_ref::<io::Error>()
            .and_then(io::Error::get_ref)
            .map(|inner| inner as &dyn Error)
            .or_else(|| error.source());
        match source {
            Some(source) => error = source,
            None => return false,
        }
    }
}

pub(crate) fn client() -> Result<Client, reqwest::Error> {
    client_builder().build()
}

fn client_builder() -> reqwest::ClientBuilder {
    Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .no_proxy()
}

pub(crate) async fn send(
    client: &Client,
    request: HttpRequest,
) -> Result<HttpResponse, RequestError> {
    let request = build_request(client, request)?;
    let started = Instant::now();
    let response = client
        .execute(request)
        .await
        .map_err(|error| RequestError::transport(error, false))?;
    read_response(response, started).await
}

fn build_request(client: &Client, request: HttpRequest) -> Result<Request, RequestError> {
    let method = Method::from(request.method);
    let mut url = parse_url(&request.url)?;
    for row in request.params.iter().filter(|row| row.is_active()) {
        if row.key.trim().is_empty() {
            return Err(RequestError::validation(
                "Enabled query parameters need a name.",
            ));
        }
        url.query_pairs_mut().append_pair(&row.key, &row.value);
    }

    let mut headers = request_headers(&request.headers)?;
    if !matches!(request.auth, Auth::None) && headers.contains_key(AUTHORIZATION) {
        return Err(RequestError::validation(
            "Choose an authentication mode or supply an Authorization header.",
        ));
    }

    if matches!(method, Method::GET | Method::HEAD) && !matches!(request.body, RequestBody::None) {
        return Err(RequestError::validation(
            "GET and HEAD requests cannot have a body.",
        ));
    }
    let body = match request.body {
        RequestBody::None => None,
        RequestBody::Json { value } => {
            serde_json::from_str::<serde_json::Value>(&value)
                .map_err(|_| RequestError::validation("The request body is not valid JSON."))?;
            headers
                .entry(CONTENT_TYPE)
                .or_insert(HeaderValue::from_static("application/json"));
            Some(value)
        }
        RequestBody::Text { value } => {
            headers
                .entry(CONTENT_TYPE)
                .or_insert(HeaderValue::from_static("text/plain; charset=utf-8"));
            Some(value)
        }
    };

    let mut builder = client.request(method, url).headers(headers);
    builder = match request.auth {
        Auth::None => builder,
        Auth::Bearer { token } => builder.bearer_auth(token),
        Auth::Basic { username, password } => builder.basic_auth(username, Some(password)),
    };
    if let Some(body) = body {
        builder = builder.body(body);
    }
    builder
        .build()
        .map_err(|_| RequestError::validation("The request contains invalid data."))
}

fn parse_url(input: &str) -> Result<Url, RequestError> {
    const INVALID_URL: &str = "Enter an absolute HTTP or HTTPS URL with a host.";

    // The URL parser accepts shorthand and repairs some malformed HTTP URLs.
    let (scheme, after_scheme) = input
        .split_once("://")
        .ok_or_else(|| RequestError::validation(INVALID_URL))?;
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        || authority.is_empty()
        || input.chars().any(|character| {
            character.is_whitespace() || character.is_control() || character == '\\'
        })
        || input.split('%').skip(1).any(|part| {
            part.as_bytes()
                .get(..2)
                .is_none_or(|digits| !digits.iter().all(u8::is_ascii_hexdigit))
        })
    {
        return Err(RequestError::validation(INVALID_URL));
    }
    if authority.contains('@') {
        return Err(RequestError::validation(
            "Use the Auth tab for URL credentials.",
        ));
    }
    let mut url = Url::parse(input).map_err(|_| RequestError::validation(INVALID_URL))?;
    if !matches!(url.scheme(), "http" | "https") || !url.has_host() {
        return Err(RequestError::validation(INVALID_URL));
    }
    url.set_fragment(None);
    Ok(url)
}

fn request_headers(rows: &[Row]) -> Result<HeaderMap, RequestError> {
    let mut headers = HeaderMap::new();
    for row in rows.iter().filter(|row| row.is_active()) {
        let name = HeaderName::from_bytes(row.key.as_bytes())
            .map_err(|_| RequestError::validation("An enabled header has an invalid name."))?;
        if matches!(
            name.as_str(),
            "host" | "content-length" | "transfer-encoding" | "connection"
        ) {
            return Err(RequestError::validation(
                "Host, Content-Length, Transfer-Encoding, and Connection are managed by the client.",
            ));
        }
        let mut value = HeaderValue::from_str(&row.value)
            .map_err(|_| RequestError::validation("An enabled header has an invalid value."))?;
        if name == AUTHORIZATION {
            value.set_sensitive(true);
        }
        headers
            .try_append(name, value)
            .map_err(|_| RequestError::validation("The request contains too many headers."))?;
    }
    Ok(headers)
}

async fn read_response(
    mut response: Response,
    started: Instant,
) -> Result<HttpResponse, RequestError> {
    let status = response.status();
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .map(|value| value.to_str().unwrap_or(""));
    let text_media = content_type.map(is_text_media);
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| ResponseHeader {
            name: name.to_string(),
            value: value.to_str().map_or_else(
                |_| value.as_bytes().escape_ascii().to_string(),
                str::to_owned,
            ),
        })
        .collect();

    let mut body = Vec::new();
    let mut truncated = false;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| RequestError::transport(error, true))?
    {
        let remaining = BODY_LIMIT - body.len();
        if chunk.len() > remaining {
            body.extend_from_slice(&chunk[..remaining]);
            truncated = true;
            break;
        }
        body.extend_from_slice(&chunk);
    }
    let elapsed_ms = started.elapsed().as_millis() as u64;
    let captured_bytes = body.len();
    let body_text = decode_text(body, text_media, truncated);
    let body_kind = if body_text.is_some() {
        BodyKind::Text
    } else {
        BodyKind::Binary
    };

    Ok(HttpResponse {
        status: status.as_u16(),
        reason: status.canonical_reason(),
        headers,
        elapsed_ms,
        captured_bytes,
        truncated,
        body_text,
        body_kind,
    })
}

fn is_text_media(content_type: &str) -> bool {
    let media = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();

    media.starts_with("text/")
        || media.ends_with("+json")
        || media.ends_with("+xml")
        || matches!(
            media.as_str(),
            "application/json"
                | "application/json-seq"
                | "application/x-ndjson"
                | "application/xml"
                | "application/javascript"
                | "application/x-www-form-urlencoded"
        )
}

fn decode_text(body: Vec<u8>, text_media: Option<bool>, truncated: bool) -> Option<String> {
    if body.is_empty() {
        return Some(String::new());
    }
    if text_media == Some(false) {
        return None;
    }
    let text = match String::from_utf8(body) {
        Ok(text) => text,
        Err(error) if truncated && error.utf8_error().error_len().is_none() => {
            // A capture ending partway through a character can still show its UTF-8 prefix.
            let valid = error.utf8_error().valid_up_to();
            let mut bytes = error.into_bytes();
            bytes.truncate(valid);
            String::from_utf8(bytes).ok()?
        }
        Err(_) => return None,
    };
    if text_media.is_none()
        && text
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\t' | '\r' | '\n'))
    {
        return None;
    }
    Some(text)
}

#[cfg(test)]
mod tests;
