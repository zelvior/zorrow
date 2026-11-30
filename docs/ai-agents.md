# Using Zorrow with AI coding agents

Zorrow exposes two surfaces for AI agents:

1. **MCP server** (`zorrow mcp`) — the primary agent interface. Any
   MCP-compatible client gets eleven browser tools over stdio.
2. **JSON-RPC 2.0 over stdio** (`zorrow serve`) — a thinner, dependency-free
   alternative if your agent cannot speak MCP.

Both are bundled in the single `zorrow` binary. No separate install, no
external browser, no LLM required.

## What the agent gets

Eleven MCP tools:

| Tool | What it does |
|---|---|
| `page.open` | Open a page (default context unless `context` is given) |
| `page.observe` | Budgeted observation in `semantic` / `dom` / `text` / `accessibility` / `network` / `diff` mode |
| `page.navigate` | Navigate an open page to a new URL |
| `page.execute` | Perform an action (click, type, fill, select, scroll, evaluate_js, …) |
| `page.close` | Close a page and release its resources |
| `page.current_url` | Current URL of a page |
| `context.create` | New isolated session (own cookies/storage/history) |
| `context.list` | List context UUIDs |
| `context.remove` | Remove a context |
| `context.capabilities` | Honest capability matrix for the backend |
| `context.persist` | Flush cookies + IndexedDB to disk |

One MCP resource:

| URI | What it is |
|---|---|
| `zorrow://capabilities` | Backend capability JSON |

Observations are **budgeted**: `max_bytes`, `max_nodes`, and `max_depth` are
explicit arguments. An agent pays for exactly the observation it needs — a
simple page yields hundreds of bytes, not megabytes of HTML.

## Getting the binary

One-liner (auto-detects platform, prefers fully-static musl on Linux so it
runs on ancient glibc distros, zero system deps):

```bash
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/zelvior/zorrow/main/scripts/install.sh | sh

# Windows (PowerShell)
powershell -NoProfile -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/zelvior/zorrow/main/scripts/install.ps1 | iex"
```

Installs to `~/.local/bin/zorrow`. Override with `ZORROW_INSTALL_DIR`.

### Or build from source

```bash
cargo build --release --bin zorrow
# binary lands at ./target/release/zorrow
```

MCP clients expect a command on `PATH`. Install it (or point the config at the
absolute path):

```bash
sudo install -m 0755 target/release/zorrow /usr/local/bin/zorrow
# or, without sudo:
export PATH="$PWD/target/release:$PATH"
```

## Claude Code / MCP config

`~/.claude/mcp.json` (or a project `.claude/mcp.json`):

```json
{
  "mcpServers": {
    "zorrow": {
      "command": "zorrow",
      "args": ["mcp"]
    }
  }
}
```

After restart, Claude Code lists the eleven `page.*` / `context.*` tools. Ask
Claude to "open a page and tell me the headings" and it will call
`page.open` then `page.observe` with `mode=semantic`.

> **Verified end-to-end with Claude Code CLI 2.1.112.** Zorrow's agent surface
> (MCP `initialize` / `tools/list` / `tools/call`, JSON-RPC `serve`, and the
> snapshot modes) was driven by an AI agent through Claude Code 2.1.112 on
> Zorrow's reference 32-bit hardware to confirm an LLM agent can use it as a
> browser, not just a human running the CLI. The measured task log is in the
> README under "Agent task log".

## Cursor

Cursor's MCP config (Settings → MCP, or `.cursor/mcp.json`):

```json
{
  "mcpServers": {
    "zorrow": {
      "command": "zorrow",
      "args": ["mcp"]
    }
  }
}
```

## Zed

`settings.json`:

```json
{
  "context_server": {
    "zorrow": {
      "command": "zorrow",
      "args": ["mcp"]
    }
  }
}
```

## Any other MCP client

The transport is plain JSON-RPC 2.0 over stdio, line-delimited. Any MCP
client that can spawn a process and speak stdio works:

```
command: zorrow
args:    ["mcp"]
```

Initialize handshake sends `initialize`, then `tools/list`, then
`tools/call`.

## Python / TypeScript SDKs (optional convenience)

The `sdks/` tree ships small wrappers if you want to drive Zorrow from a
program rather than an MCP client. Both point at `zorrow mcp` by default:

**Python** (`sdks/python`):

```python
from zorrow_sdk import ZorrowClient

async with ZorrowClient() as client:
    page = await client.page_open("https://example.com")
    obs  = await client.page_observe(page.id, mode="semantic")
    title = await client.evaluate_js(page.id, "document.title")
```

> **On 32-bit (i686) Linux, the Python SDK takes a long time to install:**
> it depends on `cryptography`, which has no prebuilt i686 wheel and must
> be compiled from source (requires Rust and a C toolchain). Expect 5–15 minutes
> for the first install. The TypeScript SDK is the faster alternative on this host.

**TypeScript** (`sdks/typescript`):

```ts
import { zorrow } from '@zelvior/zorrow-sdk';

await zorrow.connect();         // spawns `zorrow mcp`
const page = await zorrow.pageOpen('https://example.com');
const obs  = await zorrow.pageObserve(page.id, { mode: 'semantic' });
const title = await zorrow.evaluateJs(page.id, 'document.title');
```

## JSON-RPC without MCP

For agents that cannot use MCP but can pipe stdin/stdout:

```bash
echo '{"jsonrpc":"2.0","id":1,"method":"page.open","params":{"url":"https://example.com"}}' \
  | ./target/release/zorrow serve
```

`zorrow serve` speaks JSON-RPC 2.0 (`zorrow-protocol`), one request per line,
one response per line. Supported methods: `page.open`, `page.observe`,
`page.navigate`, `page.execute`, `page.close`, `page.currentUrl`. The
multi-context tools (`context.*`) are MCP-only for now.

## What Zorrow is NOT for

- **No JavaScript execution in the text backend.** Pages are fetched over
  HTTP and parsed as static HTML. Sites that only render content in
  JavaScript (SPAs, login-gated dashboards) will return whatever the server
  sends, which may be empty. The CDP backend (drives a real Chromium) and
  the QuickJS-NG bridge exist for this; the text backend is the zero-dependency
  default.
- **No screenshots in the text backend.** Visual observation requires the
  CDP backend.
- **No layout/rendering.** Text extraction uses block-level heuristics.

Pick the backend your target content actually needs.

## Tested capabilities (text backend on i686 Linux)

| Feature | Status | Notes |
|---|---|---|
| `page.open` / `page.navigate` | ✅ Works | HTTP fetch + HTML5 parse |
| `page.observe` semantic | ✅ Works | Headings, links, forms, controls, text |
| `page.observe` dom | ✅ Works | Full DOM outline with depth |
| `page.observe` text | ✅ Works | Plain text extraction |
| `page.observe` accessibility | ✅ Works | Minimal (role/tag/name from HTML) |
| `page.observe` network | ✅ Works | Resources, status, bytes, content-type |
| `page.observe` diff | ✅ Works | Diffs against an empty baseline on the first call (everything "added"), then against the prior snapshot |
| `page.execute` click | ✅ Works | Navigates when the ref is a link (link target resolved from the snapshot); `Unsupported` otherwise — no click simulation |
| `page.execute` evaluate_js | ✅ Works | Limited to `document.title`, `document.cookie`, `location.href`, etc. |
| `page.execute` fill / type / clear / select | ✅ Works | Tracks filled values per field ref_id (clear empties, select stores the chosen value) |
| `page.execute` submit | ✅ Works | Method-aware: GET (query string) / POST (urlencoded body) |
| `page.execute` scroll | ⚠️ Unsupported | No layout engine |
| `page.current_url` | ✅ Works | Tracks URL after navigate |
| `context.create` / `list` / `remove` | ✅ Works | Isolated cookie/storage sessions |
| `context.capabilities` | ✅ Works | Honest capability matrix (storage: Partial) |
| `context.persist` | ✅ Works | Cookies + IndexedDB to disk |
| Screenshots | ❌ Not available | Requires CDP backend (Chromium) |
| Full JavaScript | ❌ Not available | Requires CDP backend (Chromium) |

## Minimal-dependency setup

The text backend is the default and requires **zero external dependencies**.
It runs on any platform with Rust (and Python/Node for the SDKs). No
Chromium, no X11/Wayland, no display server. Perfect for CI, containers,
and constrained hardware.