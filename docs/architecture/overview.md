# Architecture Overview

Zorrow is modular with hard boundaries. The engine never knows about agents
or GUIs; the agent layers never touch engine internals — only the adapter
contract.

## Layers → crates

| Spec layer | Crate(s) today |
|---|---|
| 1 · Engine (HTML, DOM, networking) | `zorrow-dom`, `zorrow-backend-text`, `zorrow-backend-cdp` |
| 2 · Platform compatibility | `zorrow-core::platform` |
| 3 · Runtime (lifecycle, sessions) | `zorrow-runtime` ✅ (isolated contexts, cookies, IndexedDB, history) |
| 4 · Automation/observations | `zorrow-protocol` + observation builders in each backend |
| 5 · Agent interface | `zorrow-cli` ✅ (`info`, `capabilities`, `fetch`, `snapshot`, `serve`, `mcp`, `setup`); `zorrow-mcp` ✅ (MCP stdio server with 11 tools + 1 resource) |
| 6 · GUI | *(Phase 3, not yet)* |

## The Engine Adapter contract

`zorrow-engine-api::EngineAdapter` is the only surface a backend implements:

```rust
pub trait EngineAdapter {
    fn id(&self) -> &str;
    fn capabilities(&self) -> &EngineCapabilities;
    fn open_page(&mut self, url: &str) -> ZResult<PageId>;
    fn navigate(&mut self, page: PageId, url: &str) -> ZResult<NavigationOutcome>;
    fn current_url(&self, page: PageId) -> ZResult<String>;
    fn observe(&mut self, page: PageId, request: &SnapshotRequest) -> ZResult<Observation>;
    fn close_page(&mut self, page: PageId) -> ZResult<()>;
    fn execute(&mut self, page: PageId, action: &Action) -> ZResult<ActionResult>; /* default: Unsupported */
}
```

Rules encoded in the contract:

1. **Honest capability reporting.** `EngineCapabilities` is serialized and
   rendered verbatim; backends list the observation modes they truly serve.
2. **Unsupported > degraded.** Unsupported modes/actions return
   `Unsupported` errors/results.
3. **Revisions invalidate refs.** Element refs (`h1`, `l3`, `f1n2`, `e9`) are
   stable within a document revision; navigation bumps the revision.
4. **Budgets are explicit.** Every observation carries byte/node/depth
   budgets; bodies are capped by `RuntimeConfig`.

## Data flow (text backend)

```
URL ──validate scheme──▶ ureq (rustls, timeout, redirects)
   ──▶ body (≤ max_response_bytes)
   ──▶ html5ever tree builder ──▶ zorrow-dom Document (compact, weak-parent, iterative)
   ──▶ observe.rs builders ──▶ protocol Observation (semantic | dom | text | accessibility | network | diff)
   ──▶ CLI / MCP / JSON-RPC / SDKs
```

## Backends (today)

| Backend | Feature gate | What it does |
|---|---|---|
| `text` | default, always available | fetch → parse → six observation modes; zero external deps |
| `cdp` | `--features cdp` on `zorrow-backend-cdp` | drives an installed Chromium via CDP WebSocket |
| `lightpanda` | `--features lightpanda` (implies `cdp`) | launches Lightpanda as a subprocess and connects via its CDP server |
| `webview` | excluded from workspace (needs system webkit2gtk) | OS webview navigation + JS evaluation |
| `quickjs` | `--features quickjs` on `zorrow-quickjs-bridge` | bundled QuickJS-NG bridge for `JsBridge` trait |

## Deliberate v0 decisions

- **Single-threaded adapters.** The v0 runtime is lean by design;
  `Send`/process isolation returns with the session runtime (Phase 1–2).
- **Zorrow owns its DOM now.** Instead of adopting an external DOM type, the
  backend implements html5ever's `TreeSink` to build Zorrow's own compact
  tree — the first Phase 6 component, started small and on purpose.
- **Parse once, observe many.** Page state keeps the parsed `Document`;
  observation builders are pure functions over it, reusable by future
  backends that feed the same protocol types from rendered pages.
- **Sync adapters, async agent layer.** Backends implement the sync `EngineAdapter`;
  the MCP server (`zorrow-mcp`) wraps them in a single-threaded tokio runtime for
  CDP/WebSocket I/O. Startup stays fast because only the active backend pays.
