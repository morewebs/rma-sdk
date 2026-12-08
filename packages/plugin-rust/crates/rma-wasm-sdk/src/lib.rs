//! ABI and host-function helpers for sandboxed RMA WebAssembly plugins.
//!
//! Compile plugins with `cargo build --release --target wasm32-unknown-unknown`
//! (`crate-type = ["cdylib"]`). RMA requires three exports:
//! - `memory` (standard linear memory)
//! - `or_alloc(len: i32) -> i32`
//! - `or_call(ptr: i32, len: i32) -> i64` (`(out_ptr << 32) | out_len`)
//!
//! Host imports live in module `"openremote"`:
//! - `log(ptr, len)` (always available)
//! - `http(ptr, len) -> i32` and `take(ptr, len) -> i32` (requires `network` power;
//!   keep these unreferenced unless your manifest declares `"powers": ["network"]`,
//!   because RMA rejects modules that import functions their powers do not grant!).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct WasmChatContext {
    pub id: String,
    #[serde(default)]
    pub workspace: Option<String>,
    #[serde(default)]
    pub harness: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct WasmToolInput {
    pub tool: String,
    #[serde(default)]
    pub arguments: Value,
    #[serde(default)]
    pub settings: Map<String, Value>,
    #[serde(default)]
    pub chat: Option<WasmChatContext>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ContentItem {
    #[serde(rename = "type")]
    pub kind: String,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ToolResult {
    pub content: Vec<ContentItem>,
    #[serde(rename = "isError", default)]
    pub is_error: bool,
}

impl ToolResult {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            content: vec![ContentItem {
                kind: "text".into(),
                text: text.into(),
            }],
            is_error: false,
        }
    }

    pub fn json(value: &impl Serialize) -> Self {
        match serde_json::to_string_pretty(value) {
            Ok(s) => Self::text(s),
            Err(e) => Self::error(format!("failed to serialize JSON: {e}")),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            content: vec![ContentItem {
                kind: "text".into(),
                text: message.into(),
            }],
            is_error: true,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct HttpResponse {
    #[serde(default)]
    pub status: u16,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub body_base64: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

/// Allocate `len` bytes in linear memory for RMA to write input JSON into.
pub fn alloc_bytes(len: i32) -> i32 {
    if len <= 0 {
        return 0;
    }
    let mut buf = Vec::<u8>::with_capacity(len as usize);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr as i32
}

/// Pack a serialized JSON response into linear memory and return `(ptr << 32) | len`.
pub fn pack_result(result: &ToolResult) -> i64 {
    let bytes = serde_json::to_vec(result).unwrap_or_else(|_| {
        br#"{"content":[{"type":"text","text":"serialization error"}],"isError":true}"#.to_vec()
    });
    let len = bytes.len() as u64;
    let ptr = bytes.as_ptr() as usize as u64;
    std::mem::forget(bytes);
    ((ptr << 32) | (len & 0xffff_ffff)) as i64
}

/// Decode the UTF-8 JSON input slice passed to `or_call` and dispatch to `handler`.
///
/// # Safety
/// `ptr` and `len` must point to valid initialized memory written by the RMA host.
pub unsafe fn dispatch_call<F>(ptr: i32, len: i32, handler: F) -> i64
where
    F: FnOnce(WasmToolInput) -> ToolResult,
{
    if ptr == 0 || len < 0 {
        return pack_result(&ToolResult::error("invalid input pointer or length"));
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    let result = match serde_json::from_slice::<WasmToolInput>(slice) {
        Ok(input) => handler(input),
        Err(err) => ToolResult::error(format!("invalid tool call JSON: {err}")),
    };
    pack_result(&result)
}

#[cfg(target_arch = "wasm32")]
mod host_log {
    #[link(wasm_import_module = "openremote")]
    extern "C" {
        pub fn log(ptr: i32, len: i32);
    }
}

/// Write a diagnostic line to RMA's daemon stderr (always allowed; max 4,096 bytes).
pub fn log(message: &str) {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        host_log::log(message.as_ptr() as i32, message.len() as i32);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = message;
    }
}

/// Public-internet HTTP helper for WASM plugins that declare `"powers": ["network"]`.
///
/// Kept in its own module so plugins that do NOT call `http::request` never
/// emit WASM imports for `openremote::http` / `openremote::take`.
pub mod http {
    use super::{HttpRequest, HttpResponse};

    #[cfg(target_arch = "wasm32")]
    #[link(wasm_import_module = "openremote")]
    extern "C" {
        fn http(ptr: i32, len: i32) -> i32;
        fn take(ptr: i32, len: i32) -> i32;
    }

    pub fn request(req: &HttpRequest) -> Result<HttpResponse, String> {
        #[cfg(target_arch = "wasm32")]
        {
            let payload = serde_json::to_vec(req).map_err(|e| e.to_string())?;
            let resp_len = unsafe { http(payload.as_ptr() as i32, payload.len() as i32) };
            if resp_len <= 0 {
                return Err("host http returned empty response".into());
            }
            let mut buf = vec![0u8; resp_len as usize];
            let copied = unsafe { take(buf.as_mut_ptr() as i32, resp_len) };
            buf.truncate(copied.max(0) as usize);
            let parsed: HttpResponse = serde_json::from_slice(&buf).map_err(|e| e.to_string())?;
            if let Some(err) = parsed.error {
                return Err(err);
            }
            Ok(parsed)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = req;
            Err("openremote::http host import is only available on wasm32".into())
        }
    }
}

/// Export RMA's required `or_alloc` and `or_call` ABI symbols for a handler function.
#[macro_export]
macro_rules! export_wasm_plugin {
    ($handler:path) => {
        #[no_mangle]
        pub extern "C" fn or_alloc(len: i32) -> i32 {
            $crate::alloc_bytes(len)
        }

        #[no_mangle]
        pub extern "C" fn or_call(ptr: i32, len: i32) -> i64 {
            unsafe { $crate::dispatch_call(ptr, len, $handler) }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wasm_input_including_harness_and_model() {
        let raw = r#"{
            "tool": "slugify",
            "arguments": {"text": "Hello RMA"},
            "settings": {"sep": "-"},
            "chat": {"id": "c1", "workspace": "/repo", "harness": "claude", "model": "sonnet"}
        }"#;
        let parsed: WasmToolInput = serde_json::from_str(raw).unwrap();
        assert_eq!(parsed.tool, "slugify");
        assert_eq!(parsed.chat.unwrap().harness.as_deref(), Some("claude"));
    }
}
