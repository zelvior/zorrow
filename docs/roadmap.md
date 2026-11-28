# Zorrow Roadmap (living document)

Status markers: ✅ done · 🚧 in progress · ❌ not started. Updated 2026-11-28.

## Phase 0 — Foundation ✅ (this commit)
- ✅ Repository structure, workspace, pinned toolchain (1.100.1)
- ✅ Architecture docs, capability-report discipline, roadmap
- ✅ CI: fmt + clippy -D warnings + tests + size-optimized release build
- 🚧 Dependency license audit (cargo-deny later)

## Phase 1 — Browser Runtime 🚧
- ✅ Engine adapter trait, pages, navigation, honest capabilities
- ✅ Semantic/dom/text observations with budgets and stable refs
- ❌ Sessions, cookies, storage, history
- ❌ Multi-context runtime crate (`zorrow-runtime`)

## Phase 2 — First Browser Backend(s) 🚧
- ✅ `text` backend (HTTP + HTML5 parse; static pages)
- 🚧 CDP adapter: drive installed Chromium, lean `headless_shell` builds, and
  Lightpanda (process-isolated, AGPL-safe) — one adapter, three engines
  (see docs/engine-strategy.md)
- ❌ OS-webview adapter (WebView2/WebKitGTK)
- ❌ Servo adapter evaluation (embedding API permitting)
- ❌ Downloads, file upload, cookies via backend

## Phase 3 — Complete Graphical Browser ❌
- Browser window, tabs, address bar, bookmarks, history, settings.
- GUI stack decision comes *after* the adapter/runtime core is proven.

## Phase 4 — AI Agent Runtime ❌
- 🚧 Protocol types done (observations, refs, actions, JSON-RPC envelope)
- ❌ JSON-RPC server, MCP server, TypeScript SDK, Python SDK
- ❌ Action execution + verification (first via CDP adapter)
- ❌ Diff/network/accessibility observations

## Phase 5 — Legacy Compatibility 🚧
- ✅ Platform reporting and legacy-class classification
- 🚧 i386 / Win7 feasibility: QuickJS-NG track vs. frozen-engine track
  (see docs/competitive/obscura.md for why V8-based competitors can't follow)
- ❌ ARMv7, Windows XP experimental

## Phase 6 — Independent Engine Development 🚧
- ✅ Compact DOM (owned; html5ever-backed)
- ❌ Own CSS parser, layout, rendering (long track; adapters carry the
  product until then)

## Phase 7 — Production Readiness ❌
- Security audit, cargo-deny, fuzzing, release automation, packages.
