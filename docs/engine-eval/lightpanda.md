# Lightpanda Evaluation (for CDP backend alternative)

> **Source:** lightpanda.io docs, GitHub `lightpanda-io/browser` (2026-07 snapshot)

## TL;DR

Lightpanda is **Zig + V8**, not Rust. It speaks CDP + WebDriver BiDi, has no rendering engine,
and targets AI/automation. **Licensing: BSD-3-Clause** (permissive, no AGPL). Could replace
our Chromium CDP connection if we drive it as a subprocess (or embed via FFI — not mature).

## What it is

- Headless browser for AI agents, scraping, automation
- **No layout/paint/compositing** — just JS + DOM + Web APIs (matches our text backend philosophy)
- Network: libcurl · HTML: html5ever · JS: V8 (current upstream)
- Control surfaces: CDP server, WebDriver BiDi, built-in AI agent entry point
- **1.0 released** (~10K commits, 1.7M passing WPT subtests)
- Install: `brew install`, AUR, nightly binaries, install script

## CDP compatibility

- Implements a **subset** of CDP (enough for DOM, JS eval, network, runtime)
- No renderer domain → no screenshots, no PDF, no layout metrics
- Protocol version: claims compatibility with Puppeteer/Playwright defaults

## WebDriver BiDi

- Yes, native support (can drive it via WebDriver BiDi instead of CDP)

## Embedding options

| Approach | Status |
|---|---|
| Subprocess + CDP | ✅ Works today — launch `lightpanda --cdp` and connect |
| Zig library (FFI from Rust) | 🚧 Zig 0.17, no stable C ABI yet; manual wrapper needed |
| Rust binding crate | ❌ None published |

## V8

- Uses upstream V8 (not isolated/embedded copy) — tracked via Zig build system
- JIT enabled, snapshots supported

## Licensing

**BSD-3-Clause** — permissive. No AGPL. Can bundle or redistribute freely.

## Verdict for Zorrow

**Subprocess CDP is the pragmatic path:**
1. Add a `lightpanda` feature to `zorrow-backend-cdp` that launches Lightpanda instead of Chromium
2. Same `EngineAdapter` impl — just connects to a different CDP endpoint
3. Gives us JS-rendered observations + actions on platforms where Chromium is unavailable or too heavy

**Blockers:** Need Zig 0.17+ toolchain in CI (available on Ubuntu latest). Binary size ~50 MB.

## Action items

- [x] Add `lightpanda` feature flag to `zorrow-backend-cdp`
- [x] `connect_lightpanda()` launches Lightpanda as subprocess + `/json/list` resolves `webSocketDebuggerUrl`
- [x] CI: install Lightpanda nightly, run CDP integration test against it
- [x] Document: "How to use Lightpanda instead of Chromium" (README + docs/ai-agents.md)
- [x] Evaluate: CDP subset covers click, type, evaluate_js; screenshot not available (Lightpanda has no renderer domain)