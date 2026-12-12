# Backend capability report: `text` v0.1.0

Spec rule 18 requires explicit browser standards compatibility reports. This
file is the text backend's honest report. Last reviewed: 2026-11-28.

## Capabilities (as reported by `zorrow capabilities`)

| Capability | Value | Notes |
|---|---|---|
| JavaScript | **none** | Server-rendered HTML is what agents see; SPAs appear empty or partial |
| CSS | **none** | Not parsed at all |
| Layout | **none** | Text extraction uses block-level heuristics |
| Rendering | **none** | No screenshots, no visual observations |
| Storage | **none** | No cookies/localStorage yet |
| Network | **full** | HTTP/1.1, HTTP/2 (rustls TLS 1.2/1.3), redirects (≤ `max_redirects`), keep-alive |
| Observation modes | semantic, dom, text, accessibility, network, diff | visual → `Unsupported` |
| Screenshots / downloads / JS-eval / forms | false | `execute()` returns `Unsupported` for all 15 actions |

## Known limitations (deliberate, documented)

- No JavaScript: dynamic content is invisible. Use the future CDP adapter for
  SPAs.
- No cookies by default: session layer is opt-in via `RuntimeConfig` cookie jar
  (cookies sent/received per domain, `Max-Age` honored).
- No SSRF gate yet: private-IP blocking is planned before any networked server
  mode ships.
- No charset negotiation beyond UTF-8-lossy; non-UTF-8 documents are decoded
  lossily.
- Accessibility tree is a static DOM+ARIA approximation (computed roles, names,
  states, `aria-*` attributes); no live accessibility API, layout, or JS.
- `redirected` detection compares normalized request/final URLs.
- Response bodies > `max_response_bytes` (default 5 MiB) fail with
  `BudgetExceeded`; text observations are clamped to `max_text_bytes`
  (default 256 KiB).
- Anti-bot: UA rotation and proxy support are opt-in; no real-browser
  impersonation by default; no CAPTCHA solver; challenge detection is signaling
  only (HITL callback for human solve).

## What it is good for

Static pages: documentation, articles, search results, API responses,
price/product pages without client-side rendering — the majority of pages an
agent must read — at minimal memory, CPU, and binary cost.

## Test coverage

- Unit: protocol compactness, clamp/budget helpers, DOM sink behaviors
  (text merging, malformed-input repair, 5,000-deep nesting).
- Builder: semantic categories, label association (`label[for]`, wrapping,
  `aria-label`), ref id stability, node/depth budgets, script exclusion,
  a11y tree (hierarchy, static names/states, `aria-*` capture, wrapper pruning).
- End-to-end: CLI against a hermetic local HTTP server (no external network).
