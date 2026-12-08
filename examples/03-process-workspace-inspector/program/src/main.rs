use std::fs;
use std::io::{BufRead, Write};
use std::path::Path;

use rma_plugin_sdk::{
    Host, InitializeParams, PluginHandler, RpcError, ToolCall, ToolResult, UiRequest, serve_stdio,
};
use serde_json::{Map, Value, json};

struct Inspector {
    plugin_root: String,
    default_max: usize,
}

impl Inspector {
    fn summarize_dir(path: &Path) -> Result<Value, String> {
        let entries = fs::read_dir(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let mut files = Vec::new();
        let mut dirs = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == "node_modules" || name == "target" {
                continue;
            }
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                dirs.push(name);
            } else {
                files.push(name);
            }
        }
        files.sort();
        dirs.sort();
        Ok(json!({
            "path": path.display().to_string(),
            "directories": dirs,
            "files": files,
            "counts": { "directories": dirs.len(), "files": files.len() }
        }))
    }

    fn scan_todos(root: &Path, limit: usize) -> Vec<Value> {
        let mut hits = Vec::new();
        Self::walk_todos(root, root, limit, 0, &mut hits);
        hits
    }

    fn walk_todos(base: &Path, dir: &Path, limit: usize, depth: usize, hits: &mut Vec<Value>) {
        if depth > 4 || hits.len() >= limit {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if hits.len() >= limit {
                break;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == "node_modules" || name == "target" {
                continue;
            }
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                Self::walk_todos(base, &path, limit, depth + 1, hits);
            } else if ft.is_file() {
                let Ok(meta) = entry.metadata() else { continue };
                if meta.len() > 256 * 1024 {
                    continue;
                }
                let Ok(text) = fs::read_to_string(&path) else {
                    continue;
                };
                for (idx, line) in text.lines().enumerate() {
                    if line.contains("TODO") || line.contains("FIXME") {
                        let rel = path
                            .strip_prefix(base)
                            .unwrap_or(&path)
                            .to_string_lossy()
                            .replace('\\', "/");
                        hits.push(json!({
                            "file": rel,
                            "line": idx + 1,
                            "text": line.trim().chars().take(160).collect::<String>()
                        }));
                        if hits.len() >= limit {
                            break;
                        }
                    }
                }
            }
        }
    }
}

impl PluginHandler for Inspector {
    fn on_initialize(&mut self, params: &InitializeParams) -> Result<(), RpcError> {
        self.plugin_root = params.plugin.root.clone();
        self.on_settings_changed(&params.settings);
        Ok(())
    }

    fn on_settings_changed(&mut self, settings: &Map<String, Value>) {
        if let Some(n) = settings.get("default_max_results").and_then(Value::as_u64) {
            self.default_max = (n as usize).clamp(1, 100);
        }
    }

    fn on_tool_call<R: BufRead, W: Write>(
        &mut self,
        call: ToolCall,
        host: &mut Host<'_, R, W>,
    ) -> Result<ToolResult, RpcError> {
        let _ = host.log("info", &format!("tool call: {}", call.name));
        let target = call
            .arguments
            .get("path")
            .and_then(Value::as_str)
            .map(String::from)
            .or(call.chat.workspace)
            .unwrap_or_else(|| self.plugin_root.clone());

        match call.name.as_str() {
            "workspace_summary" => match Self::summarize_dir(Path::new(&target)) {
                Ok(summary) => Ok(ToolResult::json(&summary)),
                Err(msg) => Ok(ToolResult::error(msg)),
            },
            "find_todos" => {
                let limit = call
                    .arguments
                    .get("max_results")
                    .and_then(Value::as_u64)
                    .map(|n| (n as usize).clamp(1, 100))
                    .unwrap_or(self.default_max);
                let hits = Self::scan_todos(Path::new(&target), limit);
                Ok(ToolResult::json(&json!({ "path": target, "count": hits.len(), "items": hits })))
            }
            _ => Err(RpcError::method_not_found(format!("unknown tool '{}'", call.name))),
        }
    }

    fn on_ui_request<R: BufRead, W: Write>(
        &mut self,
        req: UiRequest,
        _host: &mut Host<'_, R, W>,
    ) -> Result<Value, RpcError> {
        match req.name.as_str() {
            "status" => Ok(json!({
                "ok": true,
                "plugin_root": self.plugin_root,
                "default_max_results": self.default_max
            })),
            "inspect" => {
                let target = req
                    .params
                    .get("path")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&self.plugin_root);
                let summary = Self::summarize_dir(Path::new(target))
                    .map_err(RpcError::internal)?;
                let todos = Self::scan_todos(Path::new(target), self.default_max);
                Ok(json!({ "summary": summary, "todos": todos }))
            }
            _ => Err(RpcError::method_not_found(format!(
                "unknown ui/request '{}'",
                req.name
            ))),
        }
    }
}

fn main() {
    let mut plugin = Inspector {
        plugin_root: ".".into(),
        default_max: 25,
    };
    if let Err(err) = serve_stdio(&mut plugin) {
        eprintln!("workspace-inspector stopped: {err}");
        std::process::exit(1);
    }
}
