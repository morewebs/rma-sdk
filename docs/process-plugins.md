# Process Plugins (`runtime: "process"`)

Process plugins are native programs shipped inside your plugin folder that RMA runs on demand and talks to over newline-delimited **JSON-RPC 2.0 on stdin/stdout**. They are the powerhouse runtime: one plugin can expose up to 16 MCP agent tools, run full-stack sidebar UI views and composer buttons via `ui/request`, invoke local CLIs or filesystems, and even start/read/steer/stop RMA chats.

Working examples & SDKs:
- Full-stack Rust example: [`examples/03-process-workspace-inspector`](../examples/03-process-workspace-inspector)
- Rust crate: [`packages/plugin-rust/crates/rma-plugin-sdk`](../packages/plugin-rust/crates/rma-plugin-sdk)
- Node helper (for prototyping or Node SEA packaging): [`packages/plugin-process-node`](../packages/plugin-process-node)

## Entry Point & Packaging Rules

```json
{
  "api": 1,
  "name": "workspace-inspector",
  "runtime": "process",
  "entry": {
    "command": "bin/workspace-inspector",
    "args": ["--root", "${OPENREMOTE_PLUGIN_ROOT}"],
    "windows": { "command": "bin/windows-x64/workspace-inspector.exe", "args": [] }
  },
  "powers": ["run_programs", "agent_tools"]
}
```

- **No bare PATH commands**: `"command": "node"` or `"python3"` is refused at install review. The executable must be a real file inside the plugin folder (checked after resolving symlinks/junctions). Ship compiled Rust/Go/C/Zig binaries, Node SEA single-file executables, or per-OS launchers inside `bin/`.
- **Platform overrides**: optional `windows`, `macos`, and `linux` keys override `command`/`args` on that OS. The entry for the user's current OS must exist at install time.

## Lifecycle & Scrubbed Environment

- **Lazy start**: one process per installed plugin per machine, started on the first `tools/call` or `ui/request` (never at boot or install).
- **Required settings gate**: if any setting has `"required": true` and is unset, RMA fails the call before starting your binary and tells the user which setting to configure.
- **Scrubbed environment**: RMA clears the daemon environment and passes only a small OS allowlist (`PATH`, `HOME`, `USER`, `TMPDIR`, `LANG`, Windows system paths, etc.) plus:
  - `OPENREMOTE_PLUGIN_ID` (`name@marketplace` or `name@marketplace~<project>`)
  - `OPENREMOTE_PLUGIN_ROOT` (plugin install directory; also the process `cwd`)
  - `OPENREMOTE_PLUGIN_DATA` (private owner-only persistent data directory for your plugin)
- **Settings & secrets arrive over JSON-RPC**, never in env vars or argv.
- **Shutdown contract**: **when stdin closes (EOF), exit promptly with code 0.** RMA closes stdin when the plugin is disabled, updated, removed, or the daemon exits.
- **Crash backoff**: if a binary exits within 60s of starting, RMA backs off restarts (1s, 2s, 4s ... up to 60s).
- **Stdout vs stderr**: stdout MUST contain ONLY UTF-8 JSON-RPC lines (max 16 MiB per line, `\n` delimited, no `Content-Length` headers). Anything written to stderr appears in daemon logs prefixed with `plugin <id>:` (truncated at 2,000 chars).

## Wire Protocol (Version 1)

### 1. `initialize` (RMA -> Plugin, 20s timeout)
```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{
  "protocol":1,
  "openremote":"0.6.13",
  "plugin":{"id":"my-plugin@local","name":"my-plugin","version":"0.1.0","root":"...","data":"...","scope":"machine"},
  "powers":["run_programs","agent_tools"],
  "settings":{"prefix":"ok","api_key":"secret-value"},
  "platform":"windows"
}}
```
Reply:
```json
{"jsonrpc":"2.0","id":1,"result":{"protocol":1}}
```

### 2. `settings/changed` (RMA -> Plugin, notification)
```json
{"jsonrpc":"2.0","method":"settings/changed","params":{"settings":{"prefix":"new"}}}
```

### 3. `tools/call` (RMA -> Plugin, `timeout_secs` default 120s / max 600s)
The agent invokes `mcp__openremote__<plugin>__<tool>`; your process receives the short `<tool>` name:
```json
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{
  "name":"workspace_summary",
  "arguments":{"path":"/repo"},
  "chat":{"id":"uuid","workspace":"/repo","harness":"claude","model":"claude-sonnet-4-6"}
}}
```
Reply with an MCP tool result (`text` and/or base64 `image` content items):
```json
{"jsonrpc":"2.0","id":7,"result":{
  "content":[{"type":"text","text":"3 directories, 12 files"}],
  "isError":false
}}
```
Use `"isError": true` for tool-level errors the agent should recover from, or a JSON-RPC `error` (`-32601`, `-32602`, `-32000`) for protocol/internal failures.

### 4. `ui/request` (RMA -> Plugin, 60s timeout)
Triggered when your sidebar view or composer button calls `window.openremote.program.request(name, params)` (routed through `POST /plugins/{id}/request`):
```json
{"jsonrpc":"2.0","id":12,"method":"ui/request","params":{"name":"inspect","params":{"path":"/repo"}}}
```
Reply with any JSON value in `result`. For work lasting longer than 60 seconds, start a background job in your process, return a job ID immediately, and let the UI poll status.

### 5. `log` (Plugin -> RMA, notification)
```json
{"jsonrpc":"2.0","method":"log","params":{"level":"info","message":"indexed 42 files"}}
```
Never log secrets.

### 6. Calling Back Into RMA (`chats/*`, Plugin -> RMA)
Each call is checked against the plugin's approved install record (and project scope if project-installed); missing powers fail with JSON-RPC error `-32003`:

| Method | Required Power | Params | Result |
|---|---|---|---|
| `chats/list` | `read_chats` | `{}` | `{"chats": [{"id","title","harness","model","status","workspace","updated_at"}]}` |
| `chats/read` | `read_chats` | `{"chat": "<id>"}` | `{"text": "..."}` |
| `chats/start` | `agent_tools` | `{"harness","workspace"?,"model"?,"effort"?,"prompt"?}` | `{"chat": "<new-id>"}` |
| `chats/prompt` | `agent_tools` | `{"chat": "<id>", "text": "..."}` | `{"queued": true}` |
| `chats/stop` | `agent_tools` | `{"chat": "<id>"}` | `{"stopped": true}` |

## Security Best Practices (Follow Worktrunk & SSH Patterns)

Because process plugins run unsandboxed as the user:
- Never invoke a shell (`sh -c`, `cmd /C`) with agent-supplied arguments. Spawn executables directly with explicit argv arrays.
- Validate user/agent identifiers strictly (reject leading `-` so arguments cannot smuggle CLI flags).
- Keep destructive or trust-granting actions (like approving hooks or trusting SSH host keys) on `ui/request` (human-only), never on `tools/call` (agent-callable).
- Always finish work and kill child subprocesses inside your tool's `timeout_secs`.

## Smoke Testing

```sh
node cli/rma-sdk.mjs validate ./my-plugin
node cli/rma-sdk.mjs smoke-process ./my-plugin --tool workspace_summary --ui status
```
