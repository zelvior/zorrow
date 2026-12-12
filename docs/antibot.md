# Anti-Bot Tooling in Zorrow

Zorrow does **not** solve CAPTCHAs, bypass paywalls, or defeat WAFs. It is a
browser runtime, not a bypass toolkit.

What it **does** provide for anti-bot encounters:

1. **Honest UA rotation** — a configurable pool of Zorrow-branded User-Agent
   strings, sticky per domain (human-like, not spoofing real browsers by
   default).
2. **Residential-proxy support** — supply your own
   `http://user:pass@host:port`; Zorrow routes all traffic through it.
3. **Deterministic challenge detection** — status codes (403/429/503) + a small
   marker table (`g-recaptcha`, `cf-challenge`, `verify you are human`, …).
4. **Human-in-the-loop callback** — your host code opens the URL in a real
   browser, the user solves it, cookies sync back, Zorrow re-fetches once.

All of this is **opt-in** and **explicitly surfaced** to the agent: the
`NavigationOutcome` carries `human_required: true` and `challenge.kind` so the
agent (or the human operator) decides what happens next.

---

## UA Rotation

The text backend reads `RuntimeConfig.ua_pool` (`Vec<String>`). Default is a
single Zorrow-branded UA:

```rust
const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (compatible; Zorrow/0.1; +https://github.com/zelvior/zorrow)";
```

If you provide a pool with multiple entries, the backend picks one **per
domain** using `hash(domain) % pool.len()` — the same site always sees the same
UA. This is more human-like than round-robin per request and requires no
persistent state.

Impersonating real browsers (Chrome, Safari, Firefox UAs) is an **explicit user
opt-in**, never the default.

---

## Residential Proxies

Set `RuntimeConfig.proxy = Some("http://user:pass@host:port".to_string())`.
The ureq agent is built with this proxy; all requests (including redirects)
route through it. No special handling — standard proxy support.

---

## Challenge Detection

After each fetch, `fetch_page` inspects the response:

| Signal | What triggers it |
|--------|------------------|
| Status 403 / 429 / 503 | Challenge pages commonly return these |
| Body contains `g-recaptcha` | Google reCAPTCHA |
| Body contains `recaptcha.net` | reCAPTCHA JS domain |
| Body contains `cf-challenge` | Cloudflare challenge |
| Body contains `captcha` | Generic captcha keyword |
| Body contains `verify you are human` | Common challenge text |
| Body contains `unusual traffic` | Google "unusual traffic" page |
| Body contains `are you a robot` | Bot-detection pages |
| Body contains `access denied` | WAF blocks |
| Body contains `checking your browser` | Cloudflare JS challenge |

When any marker matches, `PageState.human_required = true` and
`PageState.challenge_kind = Some(kind)`. The `NavigationOutcome` returned to
the agent includes these fields plus `challenge.marker` (the exact string
matched) for debugging.

---

## Human-in-the-Loop (HITL) Resolver

The backend exposes a builder:

```rust
TextBackend::with_human_resolver(self, f: Box<dyn Fn(&Url, &str) -> bool + Send + Sync>)
```

The callback receives the URL and the response body. Your host code should:

1. Open the URL in a real browser (Chromium, WebView, etc.)
2. Let the human solve the challenge
3. Extract the resulting cookies/storage
4. Sync them back into Zorrow's `CookieJar` / `StorageManager`
5. Return `true` to signal "retry the fetch"

Zorrow will re-fetch **once** after a successful resolver call. If the second
fetch still shows a challenge, it propagates `human_required` again — no
infinite loop.

---

## Ethics & Scope

**Zorrow does not:**

- Solve CAPTCHAs for you
- Bypass paywalls
- Defeat WAFs / bot detection
- Impersonate real browsers by default
- Ship any bundled solver, ML model, or fingerprint randomizer

**Use this tool for:**

- Scraping publicly-available data
- Respecting `robots.txt` and site ToS
- Letting a human operator handle the rare challenge, then continuing
  automatically

The challenge detector and HITL callback are **signaling mechanisms** — they
tell you "something is in the way." What you do next is your responsibility.