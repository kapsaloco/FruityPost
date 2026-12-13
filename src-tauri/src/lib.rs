mod http;

use tauri::Manager;

#[tauri::command]
async fn send_request(
    client: tauri::State<'_, reqwest::Client>,
    request: http::HttpRequest,
) -> Result<http::HttpResponse, http::RequestError> {
    http::send(&client, request).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri::plugin::Builder::<_, ()>::new("local-navigation")
                .on_navigation(|webview, url| {
                    if tauri::is_dev()
                        && let Some(dev_url) = &webview.app_handle().config().build.dev_url
                    {
                        return url.origin() == dev_url.origin();
                    }

                    matches!(
                        (url.scheme(), url.host_str(), url.port()),
                        ("tauri", Some("localhost"), None)
                            | ("http" | "https", Some("tauri.localhost"), None)
                    )
                })
                .build(),
        )
        .setup(|app| {
            app.manage(http::client()?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![send_request])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
