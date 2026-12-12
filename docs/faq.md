# Frequently Asked Questions

## Can an ARIA / DOM / accessibility tree be turned into a seeable screenshot?

**No — not from the accessibility tree alone.**

The accessibility tree (what `page.observe` accessibility mode returns) contains
role, name, states, `aria-*` attributes, and a document-order hierarchy. It
**does not contain geometry**: no bounding boxes, no coordinates, no font
metrics, no z-index, no computed layout. Without layout, you cannot
faithfully rasterize a page.

Options if you need pixels:

| Approach | Trade-off |
|----------|-----------|
| **CDP backend** (`zorrow-backend-cdp`) | Real Chromium renders → real screenshots. Requires a full Chromium install (~hundreds of MB). |
| **WebView backend** (`zorrow-backend-webview`) | OS WebKit renders → real screenshots. Linux needs `webkit2gtk`; Android is built in. |
| **Layout engine + rasterizer** | Build your own (or use `resvg`/`cosmic-text`/`taffy`) — it's a browser engine in itself. |
| **ARIA tree → box-drawing** | You can draw a *schematic* (ASCII boxes, SVG tree) from the a11y tree — not a pixel screenshot. |

Zorrow's position: the **text backend** gives you the clean structured data (semantic,
clean, accessibility, DOM, network, diff). The **CDP / WebView backends** give you
pixels and real JS. You pick the lane; Zorrow never fakes pixels from an a11y tree.

---

## Is there an ML model that cleans messy / broken HTML?

**No — and Zorrow doesn't need one.**

The WHATWG HTML Living Standard defines a *deterministic* parsing algorithm that
repairs malformed markup (unclosed tags, bad nesting, wrong doctypes, bare text
nodes, stray `<script>`) into a well-formed DOM. Zorrow's text backend uses
`html5ever` — a spec-compliant, pure-Rust implementation of that algorithm.
The result is already a **clean, queryable DOM**.

What agents *actually* need on top of that DOM is **noise reduction**:
- duplicate links deduped by resolved `href`
- controls without identity (no name, no role) dropped
- whitespace collapsed, boilerplate stripped
- the role-aware accessibility tree embedded in one payload

That is exactly what the new `page.observe` **`clean` mode** does. It is
*deterministic*, *reproducible*, *byte-budgeted*, and requires **no bundled
LLM, no model weights, no GPU** — it runs on the same 32-bit i686 box that the
CLI targets. If you want a neural model, you can pipe the clean JSON into one
yourself; Zorrow gives you the honest, auditable input.

---

## Does Zorrow solve CAPTCHAs / bypass paywalls / defeat WAFs?

**No.** Zorrow is a *browser runtime*, not a bypass toolkit.

What it *does* provide for anti-bot encounters:

1. **Honest UA rotation** — a configurable pool of Zorrow-branded UAs, sticky
   per domain (human-like, not spoofing).
2. **Residential-proxy support** — supply your own `http://user:pass@host:port`.
3. **Deterministic challenge detection** — status codes (403/429/503) + a small
   marker table (`g-recaptcha`, `cf-challenge`, `verify you are human`, …).
4. **Human-in-the-loop callback** — your host code opens the URL in a real
   browser, the user solves it, cookies sync back, Zorrow re-fetches once.

Zorrow never ships a CAPTCHA solver, never impersonates real browsers by
default, and never hides challenge encounters from the agent. It surfaces
`human_required: true` + `challenge.kind` so the agent (or the human
operator) decides what happens next.

---

## Why is the binary so small (2.53 MiB)?

The `text` backend contains:

- `ureq` + `rustls` (TLS 1.2/1.3, no system OpenSSL)
- `html5ever` (spec HTML5 parser, no JS engine)
- `zorrow-dom` (compact owned DOM)
- Observation builders (pure Rust, no heavy deps)
- CLI / JSON-RPC / MCP surfaces (thin)

No V8, no Chromium, no WebKit, no ICU, no system font stack, no renderer. Every
backend is opt-in behind the `EngineAdapter` trait; the shipping binary is the
text backend only.

---

## Can I run Zorrow on 32-bit / i686 / Windows 7 / ARMv7?

The **text backend** is built and tested on i686 Linux (the reference legacy
target). CDP and WebView backends require 64-bit and modern system libs.
QuickJS (via `zorrow-quickjs-bridge` feature) targets legacy but needs a
modern C toolchain to build. The roadmap's Phase 5 tracks this explicitly.

---

## How does `clean` mode differ from `semantic` + `accessibility`?

| Aspect | `semantic` | `accessibility` | `clean` |
|--------|------------|-----------------|---------|
| Links | all (incl. dupes) | — | **deduped by resolved href** |
| Controls | all | interactive only | **non-empty name only** |
| A11y tree | — | ✅ full | ✅ embedded |
| Text preview | ✅ | — | ✅ |
| Stats | ✅ | — | ✅ |
| Use case | general read | role-aware act | **structured extraction** |

`clean` is a single, noise-reduced payload for agents that extract structured
data from static pages.