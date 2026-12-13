# FruityPost v1.0

A lightweight desktop HTTP request client with **Frutiger Aero** styling.

FruityPost brings API testing to the Fruity Suite with glossy glass panels,
aqua controls, and a focused request/response workbench.

<p align="center">
  <img src="src/assets/fruitypost-screen.png" alt="FruityPost showing the HTTP request composer with method selector, URL input, Params, Auth, Headers, and Body tabs above the Response panel" width="820">
</p>

<p align="center">
  <a href="https://github.com/kapsaloco/FruityPost/releases">Downloads &amp; Releases</a>
</p>

Compose HTTP requests with query parameters, custom headers, authentication,
and raw JSON or text bodies, then inspect the response status, timing, headers,
and body natively without browser CORS limits.

## Features

- Send `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, and `OPTIONS` requests
  to `http://` and `https://` endpoints, including `localhost` and custom ports.
- Edit query parameters and request headers with per-row enable/disable
  toggles and support for repeated keys.
- Authenticate with **Bearer token** or **Basic auth** using masked credential
  fields.
- Send validated **Raw JSON** or **Raw text** request bodies with automatic
  default `Content-Type` headers.
- Inspect HTTP status, elapsed time, captured byte count, formatted **Pretty**
  JSON, **Raw** text, and response **Headers**.
- Copy the active response body or headers to the clipboard, or send with
  `Ctrl + Enter` (`⌘ + Enter` on macOS).
- Built-in safeguards: native Rust HTTP via `reqwest`, TLS verification
  enabled, no automatic redirect following (`3xx` and `Location` stay visible),
  10 s connect / 30 s total timeouts, and a 5 MiB captured-body limit.

## Usage

1. Choose an HTTP method and enter an absolute `http://` or `https://` URL.
2. Use the **Params**, **Auth**, **Headers**, and **Body** tabs to configure
   the request.
3. Select **Send** (or press `Ctrl + Enter` / `⌘ + Enter`) and inspect the
   status, body, and headers in the **Response** panel.

Select **Clear** to reset the request and response panels.

## Privacy

FruityPost runs locally without an account, cloud sync, telemetry, or proxy
server. Request state stays in memory and credentials are never persisted to
disk or logs. Outbound requests go directly from your device to the endpoint
you enter.

The Windows app uses the Microsoft Edge WebView2 runtime.

## Development

FruityPost uses Tauri 2, Rust (`reqwest`), Vite, and vanilla TypeScript.

```sh
npm ci
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri dev
```

## FruityUI

FruityPost uses [FruityUI](https://github.com/kapsaloco/FruityUI) 1.2.0 for
its Frutiger Aero components, styling, and window chrome. App-specific styles
live inside `@layer app` in [`src/styles.css`](src/styles.css).

## License

FruityPost is available under the [MIT License](LICENSE).
[FruityUI](https://github.com/kapsaloco/FruityUI) is provided under the MIT
License. Third-party dependencies retain their own licenses.
