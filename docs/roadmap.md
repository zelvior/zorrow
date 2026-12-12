# Zorrow Roadmap (living document)

Status markers: ✅ done · 🚧 in progress · ❌ not started. Updated 2026-12-12.

## Phase 0 — Foundation ✅ (this commit)
- ✅ Repository structure, workspace, pinned toolchain (1.100.1)
- ✅ Architecture docs, capability-report discipline, roadmap
- ✅ CI: fmt + clippy -D warnings + tests + size-optimized release build
- ✅ Dependency license audit (all ~160 external deps permissive: MIT/Apache-2.0/BSD/ISC;
  `r-efi` uses its MIT/Apache alternative, `webpki-roots` is CDLA-Permissive —
  no GPL-incompatible licenses)

## Phase 1 — Browser Runtime 🚧
- ✅ Engine adapter trait, pages, navigation, honest capabilities
- ✅ Semantic/dom/text observations with budgets and stable refs
- ✅ Sessions, cookies, storage, history
  - ✅ CookieJar in `zorrow-core` + wired into `text` backend (cookies sent/received per domain; `Max-Age` honored, `document.cookie` readable)
  - ✅ Multi-context runtime crate (`zorrow-runtime`): contexts, history, IndexedDB storage (default), cookie manager
  - ✅ Persistence to disk (JSON serialization ready), cross-context isolation hardening
- ✅ Text backend: method-aware form submit (GET/POST with urlencoded body) + tracked filled field values

## Phase 2 — First Browser Backend(s) 🚧
- ✅ `text` backend (HTTP + HTML5 parse; static pages)
  - ✅ Cookies sent/received per domain (storage: Partial)
  - ✅ Form submit with method awareness (GET query string / POST urlencoded body)
  - ✅ Filled field tracking for form submission
- 🚧 CDP adapter: drive installed Chromium and lean `headless_shell` builds
  (see docs/engine-strategy.md)
  - ✅ headless `--dump-dom` backend (JS-rendered observations)
  - ✅ full WebSocket CDP backend (`zorrow-backend-cdp`, actions, screenshots, real DOM)
  - ❌ headless_shell builds
- 🚧 OS-webview adapter (`zorrow-backend-webview`, WebView2/WebKitGTK/WKWebView)
  - ✅ basic skeleton: navigation + JS-rendered DOM via `evaluate_script`
  - ❌ persistent webview pool / headless mode / cookie access
- ❌ Servo adapter evaluation (embedding API permitting)
- ❌ Downloads, file upload, cookies via backend

## Phase 3 — Complete Graphical Browser ❌
- Browser window, tabs, address bar, bookmarks, history, settings.
- GUI stack decision comes *after* the adapter/runtime core is proven.

## Phase 4 — AI Agent Runtime 🚧
- ✅ Protocol types done (observations, refs, actions, JSON-RPC envelope)
- ✅ JSON-RPC server (stdio, page.open/observe/close/currentUrl/navigate/execute), MCP server ✅ (`zorrow-mcp` crate, multi-context sessions, stdio transport), TypeScript SDK ✅ (`sdks/typescript`, `@modelcontextprotocol/sdk`), Python SDK ✅ (`sdks/python`, `mcp` package)
- 🚧 Action execution + verification
  - ✅ WebView backend: JS injection for click/type/fill/clear/select/hover/scroll/press/submit/navigate/evaluate
  - ✅ Stable ref injection (`data-zorrow-ref`) via JavaScript on observe
  - ✅ CDP action execution via JS injection; `Verified` results for form actions (type/fill/clear/select), click/hover/scroll/press/screenshot/evaluate_js
  - ✅ Text backend: Accessibility (tree of roles + static ARIA names/states/`aria-*` attrs, iterative walk, pruned wrappers keep descendants), Network (fetch metadata + resource summary), Diff (empty-baseline on first call, then prior-snapshot diff) — new protocol types added
  - ✅ Text backend: method-aware form submit (GET/POST) with filled field tracking; clear empties a field, select stores the chosen value for submit
  - ✅ Text backend: click (link navigation only), fill/type/clear/select, submit, evaluate_js (whitelisted expressions)
  - ❌ Text backend: hover, scroll, press_key, screenshot, upload_file, right_click, double_click — no layout engine, honest `Unsupported`
- ✅ **Clean observation mode** — deterministic normalization: dedupe links by resolved href, drop controls with empty name/role/text, collapse whitespace, embed a11y tree + stats; `cleaned: true` flag
- ✅ **Anti-bot: honest UA rotation** — configurable Zorrow-branded pool, sticky-per-domain (hash-based), opt-in
- ✅ **Anti-bot: residential proxy support** — `RuntimeConfig.proxy`, ureq proxy wiring
- ✅ **Anti-bot: challenge detection** — status 403/429/503 + 10 body markers (`g-recaptcha`, `cf-challenge`, `verify you are human`, …)
- ✅ **Anti-bot: HITL resolver callback** — `TextBackend::with_human_resolver`, re-fetches once on `true`, propagates `human_required` + `challenge.kind` in `NavigationOutcome`

## Phase 5 — Legacy Compatibility 🚧
- ✅ Platform reporting and legacy-class classification
- 🚧 i386 / Win7 feasibility: QuickJS-NG track vs. frozen-engine track
  (V8-based competitors target modern 64-bit only; Zorrow's adapter
  architecture keeps the core portable to i686/Win7)
- ❌ ARMv7, Windows XP experimental

## Phase 6 — Independent Engine Development 🚧
- ✅ Compact DOM (owned; html5ever-backed)
- ❌ Own CSS parser, layout, rendering (long track; adapters carry the
  product until then)

## Phase 7 — Production Readiness 🚧
- ✅ cargo-deny CI step (advisories + yanked deps); config in `.config/cargo-deny.toml`
- ✅ Multi-arch release automation: 10-target matrix (musl/gnu/win/mac, x86_64/i686/aarch64), rustls-only TLS, SHA256, GitHub Release — first proven by the `v0.1.0` release (all 10 artifacts + checksums published)
- ✅ One-line installers: `scripts/install.sh` (Linux/macOS), `scripts/install.ps1` (Windows) — auto-detect platform, prefer static musl
- 🚧 Fuzzing: libFuzzer targets for HTML parse, semantic snapshot, JSON-RPC; weekly CI
- 🚧 Security audit: cargo-audit (best-effort) + `cargo deny check advisories` as the gate; weekly + on push/PR (SARIF upload dropped — cargo-audit emits no SARIF)
- 🚧 crates.io publish workflow (manual + on release); needs CARGO_REGISTRY_TOKEN secret
- ✅ Packaging CI: .deb (musl static), .rpm (musl static), Homebrew formula (all 4 targets) on release
- 🚧 Packaging templates: AUR PKGBUILD (multi-arch), .deb (glibc 2.17+), .rpm (musl), Homebrew (Linux/macOS x86_64/ARM64)
- ❌ AUR submission (manual), distro native packages (Debian, Fedora, Alpine, etc.).

## Phase 8 — Android Companion (zorrow-link) 🚧
- ✅ APK builds via Gradle + AGP 8.1 (Kotlin, API 24–34)
- ✅ Foreground service + MCP server (NanoHTTPD, port 8765, SSE transport)
- ✅ Shizuku binder integration (fallback to `Runtime.exec`)
- ✅ Headless WebView engine (off-screen 1×1 WebView, JS eval)
- ✅ 14 MCP tools: device_status, ui_get_tree, ui_tap, ui_swipe, ui_input_text,
  ui_keyevent, ui_screenshot, app_list, app_launch, clipboard_get/set,
  notifications_get, web_render, shell_exec (opt-in)
- ✅ UI: single-card dashboard (Shizuku status, server controls, safety switches, log feed)
- 🚧 CI gate (compile-only) added to CI workflow; release APK artifacts on tag push
- ❌ Unit / instrumented tests
- ❌ Play Store / F-Droid / GH Release binary distribution
