use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    thread::{self, JoinHandle},
};

use serde_json::{Value, json};

use super::*;

fn request(url: &str) -> HttpRequest {
    HttpRequest {
        method: HttpMethod::Get,
        url: url.into(),
        params: Vec::new(),
        headers: Vec::new(),
        auth: Auth::None,
        body: RequestBody::None,
    }
}

fn row(key: &str, value: &str) -> Row {
    Row {
        enabled: true,
        key: key.into(),
        value: value.into(),
    }
}

fn server(handle: impl FnOnce(TcpStream) + Send + 'static) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let thread = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        handle(stream);
    });
    (format!("http://{address}"), thread)
}

fn read_request(stream: &mut TcpStream) -> (String, Vec<u8>) {
    let mut reader = BufReader::new(stream);
    let mut headers = String::new();
    loop {
        let mut line = String::new();
        assert_ne!(reader.read_line(&mut line).unwrap(), 0);
        if line == "\r\n" {
            break;
        }
        headers.push_str(&line);
    }
    let content_length = headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map_or(0, |(_, value)| value.trim().parse().unwrap());
    let mut body = vec![0; content_length];
    reader.read_exact(&mut body).unwrap();
    (headers, body)
}

fn exchange(method: HttpMethod, reply: &'static [u8]) -> HttpResponse {
    let (url, thread) = server(move |mut stream| {
        read_request(&mut stream);
        stream.write_all(reply).unwrap();
    });
    let mut request = request(&url);
    request.method = method;
    let result = tauri::async_runtime::block_on(send(&client().unwrap(), request)).unwrap();
    thread.join().unwrap();
    result
}

#[test]
fn post_preserves_query_headers_and_raw_json_and_returns_http_errors() {
    const BODY: &str = "{ \"large\": 1e500, \"text\": \"café\" }\n";
    let (url, thread) = server(|mut stream| {
        let (headers, body) = read_request(&mut stream);
        assert!(headers.starts_with("POST /api?key=%2F&key=caf%C3%A9+%26 HTTP/1.1\r\n"));
        assert!(headers.contains("authorization: Bearer local-test\r\n"));
        assert!(headers.contains("content-type: application/vnd.test+json\r\n"));
        assert_eq!(headers.matches("x-repeat: ").count(), 2);
        assert!(!headers.contains("x-disabled"));
        assert_eq!(body, BODY.as_bytes());
        stream
            .write_all(
                b"HTTP/1.1 422 Example\r\nContent-Type: application/problem+json\r\n\
                  X-Repeat: first\r\nX-Repeat: second\r\nX-Bytes: \xff\r\n\
                  Content-Length: 2\r\nConnection: close\r\n\r\n{}",
            )
            .unwrap();
    });
    let request: HttpRequest = serde_json::from_value(json!({
        "method": "POST",
        "url": format!("{url}/api?key=%2F#unused"),
        "params": [
            {"enabled": true, "key": "key", "value": "café &"},
            {"enabled": false, "key": "", "value": "ignored"}
        ],
        "headers": [
            {"enabled": true, "key": "X-Repeat", "value": "first"},
            {"enabled": true, "key": "x-repeat", "value": "second"},
            {"enabled": true, "key": "Content-Type", "value": "application/vnd.test+json"},
            {"enabled": true, "key": " ", "value": ""},
            {"enabled": false, "key": "x-disabled", "value": "ignored"}
        ],
        "auth": {"kind": "bearer", "token": "local-test"},
        "body": {"kind": "json", "value": BODY}
    }))
    .unwrap();

    let response: Value = serde_json::to_value(
        tauri::async_runtime::block_on(send(&client().unwrap(), request)).unwrap(),
    )
    .unwrap();
    thread.join().unwrap();
    assert_eq!(response["status"], 422);
    assert_ne!(response["reason"], "Example");
    assert_eq!(response["bodyText"], "{}");
    assert_eq!(response["bodyKind"], "text");
    assert_eq!(response["capturedBytes"], 2);
    assert_eq!(response["truncated"], false);
    assert!(response["elapsedMs"].is_u64());
    let headers = response["headers"].as_array().unwrap();
    assert_eq!(
        headers
            .iter()
            .filter(|header| header["name"] == "x-repeat")
            .count(),
        2
    );
    assert!(headers.iter().any(|header| header["value"] == "\\xff"));
}

#[test]
fn builds_methods_auth_and_default_content_types() {
    let client = client().unwrap();
    for (method, expected) in [
        (HttpMethod::Get, Method::GET),
        (HttpMethod::Post, Method::POST),
        (HttpMethod::Put, Method::PUT),
        (HttpMethod::Patch, Method::PATCH),
        (HttpMethod::Delete, Method::DELETE),
        (HttpMethod::Head, Method::HEAD),
        (HttpMethod::Options, Method::OPTIONS),
    ] {
        let mut request = request("http://[::1]:8080/path?");
        request.method = method;
        let built = build_request(&client, request).unwrap();
        assert_eq!(built.method(), expected);
        assert_eq!(built.url().query(), Some(""));
        assert!(built.body().is_none());
    }

    let mut text = request("https://example.test/path");
    text.method = HttpMethod::Put;
    text.auth = Auth::Basic {
        username: "user".into(),
        password: "pass".into(),
    };
    text.body = RequestBody::Text {
        value: String::new(),
    };
    let text = build_request(&client, text).unwrap();
    assert_eq!(text.headers()[AUTHORIZATION], "Basic dXNlcjpwYXNz");
    assert_eq!(text.headers()[CONTENT_TYPE], "text/plain; charset=utf-8");
    assert_eq!(text.body().unwrap().as_bytes(), Some(&[][..]));
    assert!(text.url().query().is_none());

    let mut json = request("https://example.test/");
    json.method = HttpMethod::Patch;
    json.body = RequestBody::Json {
        value: "null".into(),
    };
    assert_eq!(
        build_request(&client, json).unwrap().headers()[CONTENT_TYPE],
        "application/json"
    );
}

#[test]
fn rejects_invalid_requests_before_network_access() {
    let client = client().unwrap();
    for url in [
        "relative",
        "file://localhost/path",
        "http:example.test",
        "http:/example.test://x",
        "http:///example.test",
        "http://example.test/a b",
        "http://example.test/%zz",
        "http://example.test\\path",
        "https://user:password@example.test/",
        "https://@example.test/",
    ] {
        assert_eq!(
            build_request(&client, request(url)).unwrap_err().kind,
            ErrorKind::Validation
        );
    }

    for (name, value) in [
        ("Host", "example.test"),
        ("Content-Length", "1"),
        ("Transfer-Encoding", "chunked"),
        ("Connection", "close"),
        ("bad name", "x"),
        ("valid", "bad\r\nvalue"),
        ("", "value"),
    ] {
        let mut request = request("http://example.test/");
        request.headers.push(row(name, value));
        assert_eq!(
            build_request(&client, request).unwrap_err().kind,
            ErrorKind::Validation
        );
    }

    let mut missing_key = request("http://example.test/");
    missing_key.params.push(row(" ", "value"));
    assert_eq!(
        build_request(&client, missing_key).unwrap_err().kind,
        ErrorKind::Validation
    );

    let mut auth_conflict = request("http://example.test/");
    auth_conflict.auth = Auth::Bearer {
        token: "secret".into(),
    };
    auth_conflict.headers.push(row("AUTHORIZATION", "custom"));
    let error = build_request(&client, auth_conflict).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Validation);
    assert!(!serde_json::to_string(&error).unwrap().contains("secret"));

    let mut invalid_json = request("http://example.test/");
    invalid_json.method = HttpMethod::Post;
    invalid_json.body = RequestBody::Json {
        value: "{invalid".into(),
    };
    assert_eq!(
        build_request(&client, invalid_json).unwrap_err().kind,
        ErrorKind::Validation
    );

    for method in [HttpMethod::Get, HttpMethod::Head] {
        let mut disallowed_body = request("http://example.test/");
        disallowed_body.method = method;
        disallowed_body.body = RequestBody::Text {
            value: String::new(),
        };
        assert_eq!(
            build_request(&client, disallowed_body).unwrap_err().kind,
            ErrorKind::Validation
        );
    }
}

#[test]
fn returns_redirect_head_and_no_content_responses() {
    let redirect = exchange(
        HttpMethod::Get,
        b"HTTP/1.1 302 Found\r\nLocation: /other\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );
    assert_eq!(redirect.status, 302);
    assert!(
        redirect
            .headers
            .iter()
            .any(|header| header.name == "location" && header.value == "/other")
    );
    assert_eq!(redirect.body_text.as_deref(), Some(""));

    let head = exchange(
        HttpMethod::Head,
        b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 10\r\n\
          Connection: close\r\n\r\n",
    );
    assert_eq!(head.captured_bytes, 0);
    assert_eq!(head.body_text.as_deref(), Some(""));

    let no_content = exchange(
        HttpMethod::Delete,
        b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n",
    );
    assert_eq!(no_content.status, 204);
    assert_eq!(no_content.body_text.as_deref(), Some(""));
}

#[test]
fn distinguishes_exact_limit_from_extra_streamed_bytes() {
    for overflow in [false, true] {
        let (url, thread) = server(move |mut stream| {
            read_request(&mut stream);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n")
                .unwrap();
            let chunk = [b'a'; 8192];
            for _ in 0..(BODY_LIMIT / chunk.len()) {
                write!(stream, "{:x}\r\n", chunk.len()).unwrap();
                stream.write_all(&chunk).unwrap();
                stream.write_all(b"\r\n").unwrap();
            }
            if overflow {
                stream.write_all(b"1\r\nb\r\n0\r\n\r\n").unwrap();
            } else {
                stream.write_all(b"0\r\n\r\n").unwrap();
            }
        });
        let response =
            tauri::async_runtime::block_on(send(&client().unwrap(), request(&url))).unwrap();
        thread.join().unwrap();
        assert_eq!(response.captured_bytes, BODY_LIMIT);
        assert_eq!(response.truncated, overflow);
        assert_eq!(response.body_text.unwrap().len(), BODY_LIMIT);
    }
}

#[test]
fn classifies_binary_and_handles_a_split_utf8_character() {
    for (header, bytes) in [
        (Some(false), b"ASCII".as_slice()),
        (Some(true), b"\xff".as_slice()),
        (None, b"\x00".as_slice()),
    ] {
        assert_eq!(decode_text(bytes.to_vec(), header, false), None);
    }
    assert_eq!(
        decode_text(b"a\xe2\x82".to_vec(), Some(true), true).as_deref(),
        Some("a")
    );
    assert_eq!(decode_text(b"a\xe2\x82".to_vec(), Some(true), false), None);
    let response = exchange(
        HttpMethod::Get,
        b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 1\r\n\
          Connection: close\r\n\r\n\xff",
    );
    assert!(matches!(response.body_kind, BodyKind::Binary));
    assert_eq!(response.captured_bytes, 1);
}

#[test]
fn distinguishes_body_deadlines_and_failed_body_reads() {
    let client = client_builder()
        .timeout(Duration::from_millis(300))
        .build()
        .unwrap();
    let (url, slow) = server(|mut stream| {
        read_request(&mut stream);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\na")
            .unwrap();
        thread::sleep(Duration::from_millis(500));
    });
    let timeout = tauri::async_runtime::block_on(send(&client, request(&url)))
        .err()
        .unwrap();
    slow.join().unwrap();
    assert_eq!(timeout.kind, ErrorKind::Timeout);

    let (url, broken) = server(|mut stream| {
        read_request(&mut stream);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\na")
            .unwrap();
    });
    let error = tauri::async_runtime::block_on(send(&client, request(&url)))
        .err()
        .unwrap();
    broken.join().unwrap();
    assert_eq!(error.kind, ErrorKind::Response);
}

#[test]
fn sanitizes_tls_errors() {
    let (url, thread) = server(|mut stream| {
        // Consume one TLS record before returning a fatal handshake alert.
        let mut record = [0; 5];
        stream.read_exact(&mut record).unwrap();
        let size = u16::from_be_bytes([record[3], record[4]]);
        stream.read_exact(&mut vec![0; usize::from(size)]).unwrap();
        stream.write_all(b"\x15\x03\x03\x00\x02\x02\x28").unwrap();
    });
    let url = url.replacen("http:", "https:", 1);
    let error = tauri::async_runtime::block_on(send(
        &client().unwrap(),
        request(&format!("{url}/?token=private-value")),
    ))
    .err()
    .unwrap();
    thread.join().unwrap();
    assert_eq!(error.kind, ErrorKind::Tls);
    assert!(
        !serde_json::to_string(&error)
            .unwrap()
            .contains("private-value")
    );
}
