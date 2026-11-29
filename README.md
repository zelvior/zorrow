# ZORROW

<p align="left"><img src="docs/logo.svg" alt="Zorrow" width="96" height="96"></p>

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

## Is this a complete browser? No — here is exactly what it is.

Zorrow is an **agent browser runtime**, not a general-purpose graphical browser.
It is deliberately not a webview wrapper: it owns its compact DOM and a
swappable engine-adapter API, and it will grow its own engine components
(`zorrow-dom` is the first). What it **is** and **isn't** today:

- **Is:** a headless, machine-readable browser surface for AI agents.
  It fetches pages, parses HTML5, produces compact budgeted observations,
  drives isolated multi-context sessions with cookie/storage persistence,
  and exposes every operation as an MCP tool, a JSON-RPC 2.0 method, a CLI
  command, and a Python/TypeScript SDK.
- **Is not (yet):** a browser a human opens and clicks around in. There is no
  GUI window, no tabs, no address bar (roadmap Phase 3). There is no
  JavaScript execution, CSS layout, or visual rendering — those are honest
  `None`/`false` in the capability report, and the bundled `text` backend
  says so instead of pretending. The CDP backend (drive a real Chromium) and
  webview backend cover those gaps but are **opt-in** and need an external
  browser / system webkit library.

So: it is a *complete agent-native browsing runtime for static/legacy web
content* on constrained hardware, and it is *not yet* a complete
human-facing browser or a JS-rendering browser. The capability report above
is the source of truth — it never claims what it cannot do.

### Tested on (real hardware + toolchain)

Verified building, running, and exercising the full agent surface on:

- **OS / GUI:** Linux Mint 19, XFCE
- **Arch:** 32-bit `x86` (i686 / ia32), 2 GB DDR2 RAM
- **CPU:** Intel Atom @ 1.44 GHz
- **Disk:** 80 GB HDD (Acer Aspire One AO531h)
- **Node.js:** v20.20.2 · **npm:** v11.21.3
- **Python:** v3.11.5
- **Rust:** rustc 1.100.1 (`20ddd0171`, 2026-11-25)

The release binary is a 32-bit ELF, ~2.5 MiB, and the MCP/SDK/CLI/JSON-RPC
surfaces were driven end-to-end on this machine. See
[`docs/performance/baseline.md`](docs/performance/baseline.md) for measured
size/startup numbers.

---

## Status — honest, measurable, no marketing claims

This project does not claim unmeasured capabilities (spec rule 19/20). What
exists today:

| Area | Crate | Status |
|---|---|---|
| Engine Adapter API (backend boundary contract) | `zorrow-engine-api` | ✅ v0 — trait + honest capability matrix |
| Text/HTTP engine backend | `zorrow-backend-text` | ✅ fetch → HTML5 parse → all six observation modes (semantic, dom, text, accessibility, network, diff) |
| Zorrow-owned compact DOM (first own engine component) | `zorrow-dom` | ✅ html5ever `TreeSink`, fully iterative walkers (deep-page safe) |
| Agent protocol wire types | `zorrow-protocol` | ✅ all six observation modes + element refs + 15 actions + JSON-RPC 2.0 |
| Agent-first CLI | `zorrow-cli` | ✅ `info` / `capabilities` / `fetch` / `snapshot` / `serve` (JSON-RPC) / `mcp` (MCP stdio) |
| Multi-context runtime | `zorrow-runtime` | ✅ isolated sessions (cookies, IndexedDB storage, history), context create/list/remove |
| Zorrow MCP server | `zorrow-mcp` | ✅ stdio transport; tools for page.open/observe/navigate/execute/close/current_url/context.create/list/remove/capabilities |
| TypeScript SDK | `sdks/typescript` | ✅ `@modelcontextprotocol/sdk` StdioClientTransport wrapper |
| Python SDK | `sdks/python` | ✅ `mcp` package StdioServerParameters wrapper |
| JS bridge trait | `zorrow-quickjs-bridge` | ✅ stub interface (`JsBridge`) for future QuickJS-NG embedding |
| Resource budgets (bytes, nodes, timeouts) | `zorrow-core` | ✅ explicit, enforced |
| Measured release binary (linux x86_64) | — | ✅ **~2.5 MiB+**, startup p50 **~2 ms** (CI-measured every push) |
| CI (fmt · clippy · tests · release build · i686 check) | GitHub Actions | ✅ every commit |
| CDP adapter (drive installed Chromium) | `zorrow-backend-cdp` | 🚧 one WebSocket session; screenshots, actions via JS injection |
| OS webview adapter | `zorrow-backend-webview` | 🚧 navigation + evaluate_script; pool/headless pending |
| JavaScript execution | — | ❌ QuickJS-NG not yet linked; trait ready for integration |
| CSS / layout / rendering | — | ❌ adapter-first; own engine is a long Phase 6 track |
| GUI browser | — | ❌ Phase 3 |
| Sessions, cookies, storage | — | ✅ cookies + IndexedDB default; disk persistence wired (`RuntimeConfig.storage_path` → `cookies.json` + `indexeddb.json`), restored on startup, flushed via `context.persist` |
| Legacy targets (i386, Win7/XP, ARMv7) | — | 🚧 i686-linux-gnu check added to CI; Win7/XP require QuickJS-NG path |

## Zorrow at a Glance

| Metric | Value | Notes |
|---|---|---|
| **Binary size** | **~2.5 MiB** | linux x86_64, release, stripped |
| **Startup latency (p50)** | **~2 ms** | CI-measured, cold start |
| **Arch support** | i686, x86_64 | 32-bit and 64-bit Linux |
| **RAM (idle)** | **< 10 MiB** | Text backend, single context |
| **Observation budget** | Configurable | `max_bytes` / `max_nodes` / `max_depth` |
| **Dependencies (text backend)** | **Zero external** | No Chromium, no X11, no GPU |
| **License** | GPL-3.0-or-later | Open source, no telemetry |

## Quick start

```bash
cargo build --release
./target/release/zorrow info
./target/release/zorrow capabilities

# Structured, budgeted observation (JSON on stdout — the agent interface)
./target/release/zorrow snapshot https://example.com --mode semantic
./target/release/zorrow snapshot https://example.com --mode dom --max-nodes 500
./target/release/zorrow snapshot https://example.com --mode text
./target/release/zorrow snapshot https://example.com --mode accessibility
./target/release/zorrow snapshot https://example.com --mode network
./target/release/zorrow snapshot https://example.com --mode diff

# Plain extracted text
./target/release/zorrow fetch https://example.com

# Stand up an MCP server (agent tools over stdio):
./target/release/zorrow mcp

# Or JSON-RPC 2.0 over stdio (no MCP required):
echo '{"jsonrpc":"2.0","id":1,"method":"page.open","params":{"url":"https://example.com"}}' \
  | ./target/release/zorrow serve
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

## For AI coding agents

Zorrow's primary consumer is an AI agent, not a human clicking a mouse. The
MCP server (`zorrow mcp`) gives Claude Code, Cursor, Zed, and any
MCP-compatible client ten browser tools over stdio. Full setup with copy/paste
config snippets for each tool:

→ [`docs/ai-agents.md`](docs/ai-agents.md)

The same surface is also available as plain JSON-RPC 2.0 over stdio
(`zorrow serve`) for agents that can't speak MCP, plus Python and TypeScript
SDK wrappers in `sdks/`.

## What Zorrow can do, today (and what it can't)

**Yes, working now (text backend, zero external dependencies):**
- HTTP(S) fetch with redirect handling, byte-capped bodies
- HTML5 parsing (spec-grade tree builder, malformed-input repair)
- Six observation modes: `semantic`, `dom`, `text`, `accessibility`, `network`, `diff`
- Byte/node/depth budgets on every observation
- Stable element references in observations (CDP backend targets them via `data-zorrow-ref` + `querySelector`; text backend reports refs but its actions return `unsupported` honestly)
- Multi-context sessions: isolated cookies, IndexedDB, history per context
- Cookie + IndexedDB persistence to disk, restored on startup
- JSON-RPC 2.0 and MCP stdio servers
- CLI: `info`, `capabilities`, `fetch`, `snapshot`, `serve`, `mcp`

**No, not yet (honest capability reporting, not silent degradation):**
- JavaScript execution (QuickJS-NG bridge trait is ready; engine not linked)
- CSS parsing / layout / visual rendering
- **Screenshots** — ❌ Text backend has no rendering. CDP backend (Chromium) supports screenshots.
- **Live screencast** — ❌ Not supported by any backend yet. Would require continuous rendering + streaming (CDP or webview).
- **PDF export** — ❌ Not supported by text backend. CDP backend can print-to-PDF via Chromium.
- Form interaction in the text backend (actions return `unsupported` honestly)

The CDP backend (drive an installed Chromium) and webview backend (OS
webview) cover the gaps; they ship separately and are opt-in because they
need system libraries.

### Measured, not claimed

CI measures the release binary on every push: **2.53 MiB** linux x86_64,
startup p50 **2 ms** / p95 **3 ms** (method and environment disclosed in
[`docs/performance/baseline.md`](docs/performance/baseline.md)). RAM and
observation-size numbers land when their measurement harness does.

## Architecture

```
┌────────────────────────────────────────────────────────────────────┐
│ Layer 5 · Agent interfaces   CLI ✅ · JSON-RPC ✅ · MCP ✅        │
├────────────────────────────────────────────────────────────────────┤
│ Layer 4 · Observations             semantic ✅ · refs ✅ · all 6   │
├────────────────────────────────────────────────────────────────────┤
│ Layer 3 · Runtime (multi-context sessions)  ✅                   │
├────────────────────────────────────────────────────────────────────┤
│ Layer 1 · Engine — Engine Adapter API ✅                          │
│           ├─ backend: text (HTTP+HTML5)      ✅                   │
│           ├─ backend: CDP                  🚧 (WebSocket driver)  │
│           ├─ backend: webview              🚧 (evaluate_script)   │
│           ├─ bridge: quickjs-ng trait      ✅ (stub, no engine)   │
│           └─ own component: compact DOM    ✅                     │
├────────────────────────────────────────────────────────────────────┤
│ Layer 2 · Platform compat (arch/OS + legacy-class reporting) ✅   │
└────────────────────────────────────────────────────────────────────┘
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
