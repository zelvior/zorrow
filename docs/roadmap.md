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
- ✅ Sessions, cookies, storage, history
  - ✅ CookieJar in `zorrow-core` + wired into `text` backend
  - ✅ Multi-context runtime crate (`zorrow-runtime`): contexts, history, IndexedDB storage (default), cookie manager
  - 🚧 Persistence to disk (JSON serialization ready), cross-context isolation hardening

## Phase 2 — First Browser Backend(s) 🚧
- ✅ `text` backend (HTTP + HTML5 parse; static pages)
- 🚧 CDP adapter: drive installed Chromium, lean `headless_shell` builds, and
  Lightpanda (process-isolated, AGPL-safe) — one adapter, three engines
  (see docs/engine-strategy.md)
  - ✅ headless `--dump-dom` backend (JS-rendered observations)
  - ✅ full WebSocket CDP backend (`zorrow-backend-cdp`, actions, screenshots, real DOM)
  - ❌ Lightpanda evaluation, headless_shell builds
- 🚧 OS-webview adapter (`zorrow-backend-webview`, WebView2/WebKitGTK/WKWebView)
  - ✅ basic skeleton: navigation + JS-rendered DOM via `evaluate_script`
  - ❌ persistent webview pool / headless mode / cookie access
- ❌ Servo adapter evaluation (embedding API permitting)
- ❌ Downloads, file upload, cookies via backend

## Phase 3 — Complete Graphical Browser ❌
- Browser window, tabs, address bar, bookmarks, history, settings.
- GUI stack decision comes *after* the adapter/runtime core is proven.

## Phase 4 — AI Agent Runtime 🚧
- 🚧 Protocol types done (observations, refs, actions, JSON-RPC envelope)
- 🚧 JSON-RPC server (stdio, page.open/observe/close/currentUrl/navigate/execute), MCP server ✅ (`zorrow-mcp` crate, multi-context sessions, stdio transport), TypeScript SDK ✅ (`sdks/typescript`, `@modelcontextprotocol/sdk`), Python SDK ✅ (`sdks/python`, `mcp` package)
- 🚧 Action execution + verification
  - ✅ WebView backend: JS injection for click/type/fill/clear/select/hover/scroll/press/submit/navigate/evaluate
  - ✅ Stable ref injection (`data-zorrow-ref`) via JavaScript on observe
  - ✅ CDP action execution via JS injection; `Verified` results for form actions (type/fill/clear/select)
- ✅ Text backend: Accessibility (ARIA roles/names), Network (fetch metadata + resource summary), Diff (semantic snapshot comparison) — new protocol types added; CDP/WebSocket pending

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
