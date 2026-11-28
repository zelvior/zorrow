# ZORROW

**The Agent Browser Runtime** — *Take Less. Enable More.*

Zorrow is a complete, lightweight, AI-first browser runtime engineered for both
modern and legacy hardware. It is two things at once:

1. **A programmable browser runtime** built for AI agents, automation, and
   machine-readable web interaction — semantic observations, stable element
   references, verified actions, honest capability reporting.
2. **A browser project** that grows its own engine components incrementally
   (see `zorrow-dom`) behind a swappable Engine Adapter API, instead of
   permanently depending on any external browser.

Zorrow follows one principle: **maximum useful browser capability per megabyte
of RAM and per CPU cycle.** AI integration is optional; the runtime never
requires an external LLM.

---

## Status — honest, measurable, no marketing claims

This project does not claim unmeasured capabilities (spec rule 19/20). What
exists today:

| Area | Crate | Status |
|---|---|---|
| Engine Adapter API (backend boundary contract) | `zorrow-engine-api` | ✅ v0 — trait + honest capability matrix |
| Text/HTTP engine backend | `zorrow-backend-text` | ✅ fetch → HTML5 parse → `semantic` / `dom` / `text` observations |
| Zorrow-owned compact DOM (first own engine component) | `zorrow-dom` | ✅ html5ever `TreeSink`, fully iterative walkers (deep-page safe) |
| Agent protocol wire types | `zorrow-protocol` | ✅ observations, element refs, 15 actions, JSON-RPC 2.0 envelope |
| Agent-first CLI | `zorrow-cli` | ✅ `info` / `capabilities` / `fetch` / `snapshot` |
| Resource budgets (bytes, nodes, timeouts) | `zorrow-core` | ✅ explicit, enforced |
| Measured release binary (linux x86_64) | — | ✅ **2.53 MiB**, startup p50 **2 ms** (CI-measured every push) |
| CI (fmt · clippy · tests · release build) | GitHub Actions | ✅ every commit |
| JSON-RPC / MCP server | — | 🚧 protocol types done; server in Phase 4 |
| CDP adapter (drive installed Chromium) | — | 🚧 next backend target |
| JavaScript execution | — | ❌ QuickJS-NG planned |
| CSS / layout / rendering | — | ❌ adapter-first; own engine is a long Phase 6 track |
| GUI browser | — | ❌ Phase 3 |
| Sessions, cookies, storage | — | ❌ Phase 1–2 |
| Legacy targets (i386, Win7/XP, ARMv7) | — | 🚧 platform reporting exists; builds come later |

## Quick start

```bash
cargo build --release
./target/release/zorrow info
./target/release/zorrow capabilities

# Structured, budgeted observation (JSON on stdout — the agent interface)
./target/release/zorrow snapshot https://example.com --mode semantic
./target/release/zorrow snapshot https://example.com --mode dom --max-nodes 500
./target/release/zorrow snapshot https://example.com --mode text

# Plain extracted text
./target/release/zorrow fetch https://example.com
```

Example output shape (`snapshot --mode semantic`, abbreviated):

```json
{"mode":"semantic","url":"https://example.com/","revision":1,"title":"Example Domain",
 "stats":{"headings":1,"links":1,"text_bytes":179},
 "headings":[{"id":"h1","level":1,"text":"Example Domain"}],
 "links":[{"id":"l1","href":"https://www.iana.org/domains/example","text":"More information..."}],
 "text":"Example Domain …"}
```

Empty fields are omitted: a simple page yields hundreds of bytes, not megabytes
of HTML.

### Measured, not claimed

CI measures the release binary on every push: **2.53 MiB** linux x86_64,
startup p50 **2 ms** / p95 **3 ms** (method and environment disclosed in
[`docs/performance/baseline.md`](docs/performance/baseline.md)). RAM and
observation-size numbers land when their measurement harness does.

## Architecture

```
┌──────────────────────────────────────────────────────────┐
│ Layer 5 · Agent interfaces   CLI ✅ · JSON-RPC 🚧 · MCP 🚧 │
├──────────────────────────────────────────────────────────┤
│ Layer 4 · Automation/observations   semantic ✅ · refs ✅  │
├──────────────────────────────────────────────────────────┤
│ Layer 3 · Runtime (pages, sessions)        🚧 Phase 1–2   │
├──────────────────────────────────────────────────────────┤
│ Layer 1 · Engine — Engine Adapter API ✅                    │
│           ├─ backend: text (HTTP+HTML5)      ✅            │
│           ├─ backend: CDP / webview          🚧            │
│           └─ own components: compact DOM     ✅ (Phase 6)  │
├──────────────────────────────────────────────────────────┤
│ Layer 2 · Platform compat (arch/OS reporting) ✅           │
└──────────────────────────────────────────────────────────┘
```

| Crate | Role |
|---|---|
| `zorrow-core` | errors, runtime/resource config, platform reporting, text budgets |
| `zorrow-protocol` | the agent wire contract (observations, refs, actions, JSON-RPC) |
| `zorrow-dom` | Zorrow-owned compact DOM, iterative walkers, text extraction |
| `zorrow-engine-api` | the `EngineAdapter` boundary + honest `EngineCapabilities` |
| `zorrow-backend-text` | first backend: fetch + parse + observation builders |
| `zorrow-cli` | the `zorrow` binary |

More in [`docs/architecture/overview.md`](docs/architecture/overview.md) and
[`docs/roadmap.md`](docs/roadmap.md).

## Non-negotiables

- The engine is independent of the GUI; automation is independent of both.
- Rendering is optional — headless and agent modes never pay for pixels.
- Every backend reports what it actually supports; unsupported operations fail
  loudly (`Unsupported`), never degrade silently.
- No telemetry, no accounts, no mandatory cloud, no bundled LLM.
- Baseline memory and binary size are product requirements, tracked in
  [`docs/performance/baseline.md`](docs/performance/baseline.md).

## Context: the headless-browser field

Obscura (Apache-2.0, ~37k★ as of 2026-11) proves the demand for agent-native
headless browsing — and serves modern 64-bit platforms only (glibc 2.35+,
Windows x86_64, V8-based). Zorrow takes structurally different lanes:
legacy/low-resource platforms, a human-facing browser, byte-budgeted
observations, and GPL-3.0 openness. See
[`docs/competitive/obscura.md`](docs/competitive/obscura.md) for the factual
comparison.

## License

GPL-3.0-or-later. Third-party dependencies are MIT/Apache-2.0 (audited in CI
later via `cargo-deny`).
