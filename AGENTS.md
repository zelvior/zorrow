# AGENTS.md

## Project Overview

**Zorrow** is an **AI-Native Browser Runtime** — purpose-built for AI agents, not humans. It provides machine-readable web interaction through budgeted observations, stable element references, verified actions, and honest capability reporting.

### Core Philosophy

- **AI-first, not human-first**: No GUI, no tabs, no address bar. Agents interact via MCP, JSON-RPC, or SDKs.
- **Honest capabilities**: Every backend reports exactly what it supports. Unsupported operations fail loudly with `Unsupported`, never silently degrade.
- **Minimal dependencies**: The default text backend requires zero external dependencies — no Chromium, no display server, no GPU.
- **Budgeted everything**: Observations have explicit byte/node/depth budgets. A simple page yields hundreds of bytes, not megabytes of HTML.

## Architecture Layers

```
Layer 5: Agent Interfaces  → CLI ✅ · JSON-RPC 2.0 ✅ · MCP ✅ · Python SDK ✅ · TypeScript SDK ✅
Layer 4: Observations      → semantic · dom · text · accessibility · network · diff (all budgeted)
Layer 3: Runtime           → Multi-context sessions (cookies, IndexedDB, history, persistence)
Layer 2: Engine Adapter    → EngineAdapter trait + EngineCapabilities (honest reporting)
Layer 1: Engine Backends   → text (HTTP+HTML5) ✅ · CDP 🚧 · webview 🚧 · QuickJS-NG trait ✅
Layer 0: Platform          → i686 Linux ✅ · x86_64 Linux ✅ · legacy targets 🚧
```

## Key Crates

| Crate | Purpose | Status |
|-------|---------|--------|
| `zorrow-core` | Errors, config, platform reporting, text budgets | ✅ |
| `zorrow-protocol` | Agent wire contract (observations, refs, actions, JSON-RPC) | ✅ |
| `zorrow-dom` | Zorrow-owned compact DOM, iterative walkers, text extraction | ✅ |
| `zorrow-engine-api` | EngineAdapter boundary + honest EngineCapabilities | ✅ |
| `zorrow-backend-text` | Fetch + parse + all 6 observation modes | ✅ |
| `zorrow-runtime` | Multi-context session layer | ✅ |
| `zorrow-mcp` | MCP stdio server | ✅ |
| `zorrow-cli` | `zorrow` binary (info/capabilities/fetch/snapshot/serve/mcp) | ✅ |
| `zorrow-backend-cdp` | Drive installed Chromium | 🚧 |
| `zorrow-backend-webview` | OS webview adapter | 🚧 |
| `zorrow-quickjs-bridge` | QuickJS-NG trait for future JS execution | ✅ (stub) |

## Agent Capabilities (Text Backend)

| Capability | Supported | Notes |
|------------|-----------|-------|
| Page open / navigate | ✅ | HTTP fetch + HTML5 parse |
| Semantic observation | ✅ | Headings, links, forms, controls, text |
| DOM observation | ✅ | Full outline with depth |
| Text observation | ✅ | Plain text extraction |
| Accessibility observation | ✅ | Role/tag/name from HTML |
| Network observation | ✅ | Resources, status, bytes, content-type |
| Diff observation | ⚠️ | Needs prior snapshot |
| Click action | ❌ | Returns `Unsupported` honestly |
| Evaluate JS | ⚠️ | Limited: `document.title`, `location.href`, `document.body.innerText`, `document.documentElement.outerHTML` |
| Fill / Type | ❌ | Returns `Unsupported` honestly |
| Form Submit | ⚠️ | Simulated GET navigation to action URL |
| Scroll | ❌ | No layout engine |
| Screenshots | ❌ | Requires CDP backend |
| PDF export | ❌ | Requires CDP backend |
| Live screencast | ❌ | Requires CDP backend |
| Multi-context sessions | ✅ | Isolated cookies, storage, history |
| Cookie/IndexedDB persistence | ✅ | Disk persistence via `storage_path` |

## Quick Start for AI Agents

### MCP Server (Primary Interface)

```bash
# Build once
cargo build --release

# Run MCP server
./target/release/zorrow mcp
```

Configure your MCP client (Claude Code, Cursor, Zed):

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

### JSON-RPC 2.0 (No MCP Required)

```bash
echo '{"jsonrpc":"2.0","id":1,"method":"page.open","params":{"url":"https://example.com"}}' \
  | ./target/release/zorrow serve
```

### TypeScript SDK

```typescript
import { zorrow } from '@zelvior/zorrow-sdk';

await zorrow.connect();
const page = await zorrow.pageOpen('https://example.com');
const obs = await zorrow.pageObserve(page.id, { mode: 'semantic' });
const title = await zorrow.evaluateJs(page.id, 'document.title');
```

### Python SDK

```python
from zorrow_sdk import ZorrowClient

async with ZorrowClient() as client:
    page = await client.page_open("https://example.com")
    obs = await client.page_observe(page.id, mode="semantic")
    title = await client.evaluate_js(page.id, "document.title")
```

## Testing as an AI Agent

All testing should be done programmatically via the agent interfaces:

```bash
# Run CLI commands programmatically
./target/release/zorrow snapshot https://example.com --mode semantic
./target/release/zorrow snapshot https://example.com --mode dom --max-nodes 500
./target/release/zorrow snapshot https://example.com --mode accessibility
./target/release/zorrow snapshot https://example.com --mode network
./target/release/zorrow fetch https://example.com

# MCP interaction (stdio JSON-RPC)
echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}' \
  | ./target/release/zorrow mcp
```

## What Zorrow Is NOT

- ❌ A human-facing browser (no GUI, no tabs, no address bar)
- ❌ A general-purpose webview wrapper
- ❌ A JavaScript execution environment (text backend)
- ❌ A visual rendering engine (no screenshots, no PDF, no screencast)
- ❌ A CSS/layout engine

## Development Guidelines

1. **No co-authors in commits** — All commits by `zelvior` only
2. **Honest capability reporting** — Never claim what you can't do
3. **Budgeted observations** — Every observation mode respects byte/node/depth limits
4. **Fail loudly** — Unsupported operations return `Unsupported`, never silently succeed
5. **Minimal dependencies** — Prefer stdlib and existing crates over new dependencies
6. **AI-native first** — Design for programmatic agent consumption, not human UX