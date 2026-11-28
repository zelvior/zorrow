# Architecture Overview

Zorrow is modular with hard boundaries. The engine never knows about agents
or GUIs; the agent layers never touch engine internals — only the adapter
contract.

## Layers → crates

| Spec layer | Crate(s) today |
|---|---|
| 1 · Engine (HTML, DOM, networking) | `zorrow-dom`, `zorrow-backend-text` |
| 2 · Platform compatibility | `zorrow-core::platform` |
| 3 · Runtime (lifecycle, sessions) | *(Phase 1–2, not yet)* |
| 4 · Automation/observations | `zorrow-protocol` + `zorrow-backend-text::observe` |
| 5 · Agent interface | `zorrow-cli` (CLI ✅; JSON-RPC/MCP Phase 4) |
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
   ──▶ observe.rs builders ──▶ protocol Observation (semantic | dom | text)
   ──▶ CLI / future JSON-RPC / MCP / SDKs
```

## Deliberate v0 decisions

- **Single-threaded adapters.** The v0 runtime is lean by design;
  `Send`/process isolation returns with the session runtime (Phase 1–2).
- **Zorrow owns its DOM now.** Instead of adopting an external DOM type, the
  backend implements html5ever's `TreeSink` to build Zorrow's own compact
  tree — the first Phase 6 component, started small and on purpose.
- **Parse once, observe many.** Page state keeps the parsed `Document`;
  observation builders are pure functions over it, reusable by future
  backends that feed the same protocol types from rendered pages.
- **No async runtime yet.** Tokio is not paid for until a component needs it;
  the sync path keeps startup and memory minimal. This will be revisited at
  the server (Phase 4) milestone.
