//! JNI bridge for the Java Android 4.4+ interface.

use std::sync::OnceLock;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request};
use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{JNI_FALSE, JNI_TRUE, jboolean, jstring};
use serde_json::Value;
use tokio::runtime::Runtime;
use tower::ServiceExt;

use crate::server::{build_router, new_state};

struct NativeApi {
    runtime: Runtime,
    router: axum::Router,
}

static API: OnceLock<NativeApi> = OnceLock::new();

fn api() -> Result<&'static NativeApi, String> {
    API.get()
        .ok_or_else(|| "native engine not initialized".to_owned())
}

fn json_error(message: &str) -> String {
    serde_json::json!({"ok": false, "error": message}).to_string()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_elgabo45_taikyokushogi_bridge_NativeBridge_initialize(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if API.get().is_some() {
        return JNI_TRUE;
    }
    let result = (|| {
        let runtime = Runtime::new().map_err(|error| error.to_string())?;
        let api = NativeApi {
            runtime,
            router: build_router(new_state()),
        };
        API.set(api)
            .map_err(|_| "native engine is already initialized".to_owned())
    })();
    if result.is_ok() { JNI_TRUE } else { JNI_FALSE }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_elgabo45_taikyokushogi_bridge_NativeBridge_nativeRequest(
    mut env: JNIEnv,
    _class: JClass,
    method: JString,
    path: JString,
    body: JString,
) -> jstring {
    let output = (|| -> Result<String, String> {
        let method: String = env
            .get_string(&method)
            .map_err(|error| error.to_string())?
            .into();
        let path: String = env
            .get_string(&path)
            .map_err(|error| error.to_string())?
            .into();
        let body_text: String = env
            .get_string(&body)
            .map_err(|error| error.to_string())?
            .into();

        let method = method
            .parse::<Method>()
            .map_err(|error| format!("invalid HTTP method: {error}"))?;
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("accept", "application/json")
            // The Java app is a single client: pin one session id so every
            // request shares its game even if the process was started in
            // server session mode. Shared mode ignores the header.
            .header("x-session-id", "native");
        let body = if body_text.trim().is_empty() {
            Body::empty()
        } else {
            let value: Value = serde_json::from_str(&body_text)
                .map_err(|error| format!("invalid JSON body: {error}"))?;
            request = request.header("content-type", "application/json");
            Body::from(value.to_string())
        };

        let api = api()?;
        let response = api
            .runtime
            .block_on(
                api.router.clone().oneshot(
                    request
                        .body(body)
                        .map_err(|error| format!("failed to build request: {error}"))?,
                ),
            )
            .map_err(|error| format!("native API failed: {error}"))?;
        let status = response.status();
        let bytes = api
            .runtime
            .block_on(to_bytes(response.into_body(), usize::MAX))
            .map_err(|error| error.to_string())?;
        let payload = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
        };
        Ok(serde_json::json!({
            "ok": status.is_success(),
            "status": status.as_u16(),
            "body": payload,
        })
        .to_string())
    })();

    let output = match output {
        Ok(value) => value,
        Err(error) => json_error(&error),
    };
    match env.new_string(output) {
        Ok(value) => value.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
