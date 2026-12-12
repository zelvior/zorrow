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

**Default build (text backend — zero external deps):**

```bash
cargo build --release --bin zorrow
# binary lands at ./target/release/zorrow
```

**With CDP backend (drives an installed Chromium/Chrome):**

```bash
cargo build --release --bin zorrow --features cdp
```

MCP clients expect a command on `PATH`. Install it (or point the config at the
absolute path):

```bash
sudo install -m 0755 target/release/zorrow /usr/local/bin/zorrow
# or, without sudo:
export PATH="$PWD/target/release:$PATH"
```

## Backend selection via flags

The CLI supports two global flags to pick your backend without editing config files:

| Flag | What it does | Required feature |
|---|---|---|
| `--cdp-endpoint ws://host:port/json` | Connect to an existing Chromium/Chrome instance | `--features cdp` |

These override whatever is stored in `~/.config/zorrow/zorrow.toml`. Use them when you want to switch backends per-session without touching config.

## Setup wizard

Run the interactive setup wizard to configure any backend:

```bash
zorrow setup                    # text (default, no deps needed)
zorrow setup --backend cdp      # interactive CDP configuration
zorrow setup --backend webview  # OS webview setup
zorrow setup --backend quickjs  # QuickJS-NG bridge setup
```

Non-interactive mode (CI / scripts):

```bash
zorrow setup --backend cdp --non-interactive \
  --cdp-endpoint ws://127.0.0.1:9222
```

The wizard writes `~/.config/zorrow/zorrow.toml`. The MCP server reads this file
automatically on startup; use `--cdp-endpoint` only when you
need to override for a specific session.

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
- **Screenshots / live rendering** — ❌ Not in text backend; available with CDP backend (Chromium).
- **Full layout engine** — ❌ Text extraction uses block-level heuristics. The CDP backend renders pages fully.

## Tested capabilities (text backend on i686 Linux)

| Feature | Status | Notes |
|---|---|---|
| `page.open` / `page.navigate` | ✅ Works | HTTP fetch + HTML5 parse |
| `page.observe` semantic | ✅ Works | Headings, links, forms, controls, text |
| `page.observe` dom | ✅ Works | Full DOM outline with depth |
| `page.observe` text | ✅ Works | Plain text extraction |
| `page.observe` accessibility | ✅ Works | Tree with roles, names (labelledby → aria-label → alt → label → content → title), states (`disabled`, `checked`, `expanded`…), `aria-*` attributes |
| `page.observe` network | ✅ Works | Resources, status, bytes, content-type |
| `page.observe` diff | ✅ Works | Diffs against an empty baseline on the first call (everything "added"), then against the prior snapshot |
| `page.observe` clean | ✅ Works | Deduped links, non-empty controls only, a11y tree embedded, `cleaned: true` |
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

## Backend comparison

| Feature | Text | CDP (Chromium) |
|---|---|---|
| Static page fetch | ✅ | ✅ |
| HTML5 parsing | ✅ | — |
| Seven observation modes | ✅ (+ clean) | ✅ |
| JavaScript execution | ❌ | ✅ |
| Screenshots | ❌ | ✅ |
| Real DOM navigation | ❌ | ✅ |
| External deps | None | Browser required |
| Build feature gate | Default | `--features cdp` |

## Anti-bot capabilities (text backend)

| Feature | Status | Notes |
|---|---|---|
| Honest UA rotation | ✅ Works | Zorrow-branded pool, sticky-per-domain (hash-based), opt-in via `RuntimeConfig.ua_pool` |
| Residential proxy support | ✅ Works | `RuntimeConfig.proxy = "http://user:pass@host:port"` |
| Challenge detection | ✅ Works | Status 403/429/503 + 10 body markers; sets `human_required` + `challenge.kind` |
| HITL resolver callback | ✅ Works | `TextBackend::with_human_resolver`; re-fetches once, sync cookies manually |

See [`docs/antibot.md`](antibot.md) for full details, ethics, and the challenge marker table.

## CDP backend setup

For JavaScript-rendered pages, screenshots, or full browser automation, you need the CDP backend:

```bash
# Build with CDP support
cargo build --release --bin zorrow --features cdp

# Launch Chromium headless with remote debugging
chromium --headless --remote-debugging-port=9222 --no-sandbox &
./target/release/zorrow --cdp-endpoint ws://127.0.0.1:9222/json mcp
```

You can also run the interactive setup wizard to configure backends:

```bash
# Text backend (default, no deps)
zorrow setup

# CDP backend
zorrow setup --backend cdp

# Non-interactive mode for CI
zorrow setup --backend cdp --non-interactive --cdp-endpoint ws://127.0.0.1:9222
```

The wizard writes `~/.config/zorrow/zorrow.toml` with your configuration. The MCP server reads this automatically, so you only need flags when you want to override the config.