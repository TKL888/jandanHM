//! # jandan_core
//!
//! Rust core for the HarmonyOS 煎蛋 app: HTTP, HTML/JSON parsing, favorites,
//! settings and caches. The crate exposes a tiny C ABI consumed by the OHOS
//! NAPI glue in `entry/src/main/cpp/napi_bridge.cpp`:
//!
//! * `jd_init(dataDir)`          -> 0 on success
//! * `jd_call(request, &out)`    -> 0; `out` is a JSON envelope (must be freed)
//! * `jd_free_string(out)`       -> releases the string returned by `jd_call`
//!
//! `request` shape: `{ "method": "feed", "params": { "channel": "news" } }`.
//! Response shape: `{ "ok": true, "data": ... }` or
//! `{ "ok": false, "error": { "kind", "message", "retryable" } }`.

pub mod api;
pub mod error;
pub mod html;
pub mod model;
pub mod net;
pub mod parse;
pub mod service;
pub mod store;

use error::CoreError;
use model::{CoreErrorJson, Envelope};
use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::path::PathBuf;
use std::sync::OnceLock;

static SERVICE: OnceLock<service::Service> = OnceLock::new();

fn envelope(result: Result<Value, CoreError>) -> String {
    let env = match result {
        Ok(data) => Envelope {
            ok: true,
            data: Some(data),
            error: None,
        },
        Err(error) => Envelope {
            ok: false,
            data: None,
            error: Some(CoreErrorJson {
                kind: error.kind,
                message: error.message,
                retryable: error.retryable,
            }),
        },
    };
    serde_json::to_string(&env).unwrap_or_else(|_| {
        r#"{"ok":false,"error":{"kind":"internal","message":"序列化失败","retryable":false}}"#
            .to_string()
    })
}

fn dispatch(request: &str) -> Result<Value, CoreError> {
    let value: Value = serde_json::from_str(request)
        .map_err(|e| CoreError::bad_request(format!("请求 JSON 无效：{e}")))?;
    let method = value["method"]
        .as_str()
        .ok_or_else(|| CoreError::bad_request("缺少 method"))?;
    let params = value.get("params").cloned().unwrap_or_else(|| json!({}));
    if !params.is_object() && !params.is_null() {
        return Err(CoreError::bad_request("params 必须是对象"));
    }
    let service = SERVICE
        .get()
        .ok_or_else(|| CoreError::internal("核心库尚未初始化，请先调用 init(dataDir)"))?;
    service.dispatch(method, &params)
}

/// Initialize the core with a writable sandbox directory. Idempotent.
///
/// # Safety
/// `data_dir` must point to a NUL-terminated C string, or be null.
#[no_mangle]
pub unsafe extern "C" fn jd_init(data_dir: *const c_char) -> c_int {
    if SERVICE.get().is_some() {
        return 0;
    }
    if data_dir.is_null() {
        return 1;
    }
    let dir = match CStr::from_ptr(data_dir).to_str() {
        Ok(s) if !s.is_empty() => s.to_string(),
        _ => return 2,
    };
    match store::Store::new(PathBuf::from(dir)).map(service::Service::new) {
        Ok(service) => {
            let _ = SERVICE.set(service);
            0
        }
        Err(_) => 3,
    }
}

/// Execute one method. `out` receives a heap allocated JSON string owned by the
/// caller, which must release it with `jd_free_string`.
///
/// # Safety
/// `request` must be a valid NUL-terminated C string and `out` a valid pointer
/// to a `*mut c_char`. Panics are caught so they never unwind into C++.
#[no_mangle]
pub unsafe extern "C" fn jd_call(request: *const c_char, out: *mut *mut c_char) -> c_int {
    if request.is_null() || out.is_null() {
        return 1;
    }
    let request = match CStr::from_ptr(request).to_str() {
        Ok(s) => s.to_string(),
        Err(_) => return 2,
    };

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        envelope(dispatch(&request))
    }))
    .unwrap_or_else(|_| envelope(Err(CoreError::internal("核心库内部错误，请稍后重试"))));

    match CString::new(result) {
        Ok(value) => {
            *out = value.into_raw();
            0
        }
        Err(_) => 3,
    }
}

/// # Safety
/// `ptr` must come from `jd_call` and must be freed exactly once.
#[no_mangle]
pub unsafe extern "C" fn jd_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_shape() {
        let ok = envelope(Ok(json!({ "value": 1 })));
        assert!(ok.contains("\"ok\":true"));
        let err = envelope(Err(CoreError::network("断网")));
        assert!(err.contains("network"));
        assert!(err.contains("\"ok\":false"));
    }

    #[test]
    fn rejects_malformed_request() {
        assert!(dispatch("not json").is_err());
        assert!(dispatch(r#"{"params":{}}"#).is_err());
    }
}
