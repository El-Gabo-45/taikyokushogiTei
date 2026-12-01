use axum::body::Body;
use axum::http::{Method, Request};
use http_body_util::BodyExt;
use serde_json::Value;
use taikyokushogi::server::{build_router, new_state};
use tauri::State;
use tower::ServiceExt;

struct NativeApi {
    router: axum::Router,
}

#[tauri::command]
async fn api_request(
    api: State<'_, NativeApi>,
    method: String,
    path: String,
    body: Option<Value>,
) -> Result<Value, String> {
    let method = method
        .parse::<Method>()
        .map_err(|error| format!("invalid HTTP method: {error}"))?;
    let mut request = Request::builder()
        .method(method)
        .uri(&path)
        .header("accept", "application/json");
    let body = match body {
        Some(value) => {
            request = request.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let response = api
        .router
        .clone()
        .oneshot(
            request
                .body(body)
                .map_err(|_| "failed to construct native API request".to_owned())?,
        )
        .await
        .unwrap_or_else(|never| match never {});
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .map_err(|error| error.to_string())?
        .to_bytes();
    let payload = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?
    };
    if status.is_success() {
        Ok(payload)
    } else {
        let message = payload
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or_else(|| status.canonical_reason().unwrap_or("native API error"));
        Err(format!("HTTP {}: {message}", status.as_u16()))
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(NativeApi {
            router: build_router(new_state()),
        })
        .invoke_handler(tauri::generate_handler![api_request])
        .run(tauri::generate_context!())
        .expect("error while running Taikyoku Shogi Tauri application");
}
