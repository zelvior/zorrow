# Engine strategy: foundations vs. backends

Decision record, fact-checked 2026-11-28 against the projects' published
repositories and metadata. Companion documents:
[`docs/competitive/obscura.md`](competitive/obscura.md), the
[roadmap](../roadmap.md), and the [adapter contract](../../crates/zorrow-engine-api/).

## The rule

Zorrow never adopts an engine as a *foundation*. Engines are plugged in as
*backends* behind `zorrow-engine-api`, each reporting its real capabilities.
The strategy question is therefore never "which engine do we marry?" but
"which backends, in which order, does the adapter architecture serve?"

## Evaluated options

### Option 1 — Stripped-down Chromium build (JIT-less, `headless_shell`, feature flags)

Techniques are real: `v8_enable_jit = false` runs V8's Ignition interpreter
only (shipped by Chromium on iOS; ~2–3× JS slowdown, no JIT/W^X hazards),
`headless_shell` strips the UI layer, and WebRTC/PDFium/GPU/Widevine can be
pruned via `args.gn`.

What the flags do **not** change:

- **OS floor.** Chromium 109 (2023) was the last Windows 7/8.1/32-bit build;
  current Chromium cannot target Win7 and requires modern glibc. Feature
  stripping does not reopen those doors.
- **Architectural floor.** Multi-process Mojo, the network stack, and
  ~100 MB-class binaries remain; weight is redistributed, not removed.
- **Maintenance cost.** Any Chromium fork inherits a monthly CVE treadmill
  against a ~35 M-line codebase.

**Verdict:** legitimate *distribution* shape for a lean agent-browser binary;
poor *foundation*. Zorrow consumes it, if at all, through the CDP adapter as
an external process maintained by someone else.

### Option 2a — Lightpanda (Zig, agent-first headless browser)

Repo facts: 42.7k stars, ~12.6k commits, active daily (layout box-model work
in recent commits), Debian APT distribution, **AGPL-3.0**, V8 for JavaScript.

- Closest philosophical peer to Zorrow's agent-first thesis; independently
  validates the category.
- V8 → same modern-OS floor as Obscura; not a legacy lane.
- **AGPL-3.0:** Zorrow (GPL-3.0) must not link AGPL code. Process-isolated
  adapter use is fine and is the only sanctioned integration path.

**Verdict:** competitor and potential adapter target via its CDP server;
never a linked dependency.

### Option 2b — Playwright's WebKit (JavaScriptCore)

Smaller than Chromium and JSC instead of V8, but it is a CI automation
harness, not a stable embeddable engine: per-release browser revisions,
modern-OS-only (Ubuntu 20.04+/macOS 11+/Win10, 64-bit).

**Verdict:** possible future adapter target; not a foundation.

### Option 2c — Servo (Rust + SpiderMonkey)

Repo facts: 38.7k stars, MPL-2.0, versioned v0.6→v0.8 embedding releases,
active daily. Official platforms: **64-bit** macOS/Linux/Windows/OpenHarmony/
Android; Windows builds require the Windows 10 SDK.

- Best component library available to Zorrow: `html5ever` is already in use;
  stylo and friends are Phase 6 candidates; MPL-2.0 is GPLv3-compatible and
  linkable.
- Even Servo's floor is 64-bit + Windows 10 — the Rust core cross-compiles
  well, but platform deps pin the floor.

**Verdict:** future adapter candidate (embedding API permitting) and the
primary upstream for owned engine components; not a legacy unlock.

## Conclusion reached by elimination

Every engine behind every evaluated option — V8, JSC, SpiderMonkey (current),
Chromium — has a modern-OS floor. **No shortcut to legacy support exists to
borrow; it must be built.** That confirms Zorrow's Phase 5/6 bet: the legacy
lane requires owned components (QuickJS-NG as the JS engine, Zorrow DOM,
progressive CSS/layout), possibly plus frozen-engine forks (Pale Moon model)
for specific niches.

## Backend priority (resulting order)

1. **CDP adapter** — one adapter, three engines: stock Chrome/Chromium, lean
   `headless_shell` builds, and Lightpanda (process-isolated). Unlocks JS,
   actions, screenshots, and SPA coverage.
2. **OS webview adapter** (WebView2 / WebKitGTK) — zero-install engine from
   the platform.
3. **Servo adapter** — evaluate once embedding APIs stabilize; stylo and
   Servo crates feed Phase 6 simultaneously.
4. **Native QuickJS-NG track** — the only route to the legacy lane; carries
   Zorrow's own-engine bet.

License note maintained by rule: AGPL backends (Lightpanda) are consumed as
separate processes only; MPL-2.0 components (Servo crates) may be linked.
