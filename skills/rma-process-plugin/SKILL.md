---
name: rma-process-plugin
description: Build an RMA Process plugin (`runtime: "process"`) - native agent tools (`tools/call`), full-stack sidebar UI or composer buttons (`ui/request` via `openremote.program.request`), local CLI/filesystem wrappers, or bidirectional `chats/*` orchestration.
---

# Building an RMA Process Plugin

Read [`../rma-develop/references/contracts.md`](../rma-develop/references/contracts.md) for manifest caps, powers, and exact tool-name length budgets (`plugin.len + tool.len <= 45`).

## 1. Choose Implementation & Manifest Layout

Ship a real compiled executable inside the plugin folder (Rust with `packages/plugin-rust/crates/rma-plugin-sdk`, Go, Zig, or a bundled Node SEA binary). Bare PATH commands (`node`, `python3`) are refused at install review.

Configure `openremote.json`:
- `"api": 1`, `"runtime": "process"`.
- `"entry"` with per-OS confined paths (`command`, `args`, `windows`, `macos`, `linux`).
- `"powers"`: include `"run_programs"` and `"agent_tools"` when offering tools; add `"read_chats"` only if calling `chats/list` or `chats/read`; add `"network"` honestly if reaching the internet.
- `"contributes.tools"`: up to 16 tools (`snake_case`, `input_schema` with `"type": "object"`, <= 4,096 bytes, `read_only`, `timeout_secs` 1..600).
- Optional full-stack UI: add `"contributes.views"` (`place: "sidebar"`) and/or `"contributes.composer_inputs"` (each button MUST declare its own relative `entry` HTML/JS file).

## 2. Implement the JSON-RPC 2.0 Stdio Protocol (v1)

Speak newline-delimited UTF-8 JSON on stdin/stdout (no `Content-Length` headers; max 16 MiB/line; write diagnostics only to stderr or `log` notifications):
1. **`initialize`** (within 20s): store `plugin.root`, `plugin.data`, `powers`, and `settings` (includes raw secrets), then reply `{"jsonrpc":"2.0","id":<id>,"result":{"protocol":1}}`.
2. **`settings/changed`** (notification): replace in-memory settings immediately.
3. **`tools/call`**: dispatch on `params.name` (short tool name without `<plugin>__` prefix), read `params.arguments` and `params.chat` (`id`, `workspace`, `harness`, `model`), return `{"content":[{"type":"text","text":"..."}],"isError":false}`. Use `"isError": true` for recoverable agent errors.
4. **`ui/request`** (60s timeout): handle `window.openremote.program.request(name, params)` from your sidebar view or composer button. Return JSON immediately for long jobs and let the UI poll.
5. **Host callbacks** (optional): send JSON-RPC requests (`chats/list`, `chats/read`, `chats/start`, `chats/prompt`, `chats/stop`) and handle `-32003` gracefully if power or project scope refuses the call.
6. **Stdin EOF**: exit cleanly with status `0` as soon as stdin closes.

## 3. Harden Subprocess & Security Boundaries

Process plugins run unsandboxed as the user under a scrubbed environment (`OPENREMOTE_PLUGIN_ID`, `OPENREMOTE_PLUGIN_ROOT`, `OPENREMOTE_PLUGIN_DATA`, plus minimal OS vars):
- Spawn external binaries directly with argv arrays - never pass agent input through a shell.
- Reject leading `-` on identifiers (branch names, host names, flag values) to prevent option injection.
- Keep trust-granting or destructive approvals (approving hooks, trusting keys, installing tools) on `ui/request` only, never exposed as an agent `tools/call`.
- Terminate child processes inside `timeout_secs`, and never log secrets to stderr or `log`.
- Remember: UI pages of a process plugin call `openremote.program.request(name, params)` and cannot call `openremote.fetch` or `openremote.chats.*` directly.

## 4. Build & Verify Before Finishing

1. Compile and stage the OS binary into the path declared in `openremote.json` (plus commit/document `build.sh`).
2. Run `node cli/rma-sdk.mjs validate <plugin-dir>` and confirm `[PASS]`.
3. Run `node cli/rma-sdk.mjs smoke-process <plugin-dir> --tool <tool_name> [--args '<json>'] [--ui <req_name>]` and confirm `[PASS]` (verifies scrubbed env, `initialize`, stdout JSON hygiene, tool/UI replies, and clean exit on stdin EOF).
