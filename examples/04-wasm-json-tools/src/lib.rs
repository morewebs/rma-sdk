use rma_wasm_sdk::{ToolResult, WasmToolInput, export_wasm_plugin, log};
use serde_json::Value;

fn slugify(text: &str, sep: &str) -> String {
    let mut out = String::new();
    let mut last_sep = true;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_sep = false;
        } else if !last_sep {
            out.push_str(sep);
            last_sep = true;
        }
    }
    while out.ends_with(sep) && !sep.is_empty() {
        out.truncate(out.len() - sep.len());
    }
    out
}

fn handle(input: WasmToolInput) -> ToolResult {
    log(&format!("json-tools: calling {}", input.tool));
    match input.tool.as_str() {
        "json_format" => {
            let raw = input
                .arguments
                .get("json")
                .and_then(Value::as_str)
                .unwrap_or("");
            let compact = input
                .arguments
                .get("compact")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            match serde_json::from_str::<Value>(raw) {
                Ok(parsed) => {
                    let formatted = if compact {
                        serde_json::to_string(&parsed)
                    } else {
                        serde_json::to_string_pretty(&parsed)
                    };
                    match formatted {
                        Ok(s) => ToolResult::text(s),
                        Err(e) => ToolResult::error(format!("format failed: {e}")),
                    }
                }
                Err(e) => ToolResult::error(format!("invalid JSON: {e}")),
            }
        }
        "slugify" => {
            let text = input
                .arguments
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("");
            let sep = input
                .settings
                .get("separator")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or("-");
            ToolResult::text(slugify(text, sep))
        }
        other => ToolResult::error(format!("unknown tool '{other}'")),
    }
}

export_wasm_plugin!(handle);
