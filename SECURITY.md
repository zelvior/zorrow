# Security Policy

## Supported Versions

| Version | Supported |
|---------|-----------|
| 0.1.x   | ✅ Current development |

## Reporting a Vulnerability

Report security vulnerabilities privately to **zelvior@proton.me** (or via GitHub Security Advisories).

Do **not** open public issues for security vulnerabilities.

## What We Consider a Vulnerability

- **Code execution** via malformed HTML/HTTP responses
- **SSRF** via page.open/navigate with internal URLs
- **Path traversal** via persistence (cookies/IndexedDB) write/read
- **DoS** via unbounded resource consumption (observation budgets mitigate this)
- **Credential leakage** via cookie/storage persistence

## What We Do NOT Consider a Vulnerability

- Text backend returning `Unsupported` for JS execution, screenshots, form interaction — this is **honest capability reporting**, not a bug
- CDP backend requiring an installed Chromium — this is an **opt-in dependency**, not a vulnerability
- Lack of GUI — Zorrow is an **agent-native** runtime, not a human browser

## Security Model

### Text Backend (Default)

- **No JavaScript execution** — eliminates XSS, prototype pollution, eval injection
- **No CSS/layout** — eliminates layout-based side channels
- **No rendering** — eliminates screenshot/PDF attack surface
- **HTTP fetch only** — `ureq` with redirect limits, byte caps, timeout
- **HTML5 parse only** — `html5ever` spec-grade tree builder with malformed-input repair
- **Observation budgets** — `max_bytes`, `max_nodes`, `max_depth` enforced on every observation
- **Isolated contexts** — Each context has separate cookie jar, IndexedDB, history

### Network Security

- **No automatic cookie handling** — Text backend does not send cookies (explicit opt-in via context config)
- **Redirect limits** — Max 10 redirects per request
- **Body size limits** — Configurable `max_response_bytes` (default 10 MiB)
- **Timeout** — Configurable request timeout (default 30s)
- **No proxy by default** — Agent controls all network via context config

### Persistence Security

- **Storage path** — Configured via `RuntimeConfig.storage_path` (default: `~/zorrow_data`)
- **File permissions** — Created with default umask; agent controls filesystem access
- **No encryption** — Cookies/IndexedDB stored as JSON; agent should encrypt at rest if needed

### CDP Backend (Opt-in)

When enabled, inherits Chromium's security model:
- Full JavaScript execution (V8 sandbox)
- Same-origin policy enforced by Chromium
- Screenshots/PDF via CDP — agent controls output path
- Requires installed Chromium — supply chain trust is on the system package

## Hardening Checklist (for deployments)

- [ ] Set `RuntimeConfig.storage_path` to a dedicated, permissioned directory
- [ ] Set `max_response_bytes` appropriate for your threat model
- [ ] Set request timeout appropriate for your environment
- [ ] Run in a container/sandbox with no network access to internal services (prevents SSRF)
- [ ] Use separate contexts for different trust domains
- [ ] Call `context.persist` explicitly — don't rely on automatic flush
- [ ] Monitor `context.capabilities` — never assume a feature exists

## Responsible Disclosure Timeline

- **Acknowledgment**: Within 48 hours
- **Initial assessment**: Within 7 days
- **Fix timeline**: Depends on severity; critical fixes within 30 days
- **Disclosure**: Coordinated after fix is released

## Scope

This policy covers:
- `zorrow` binary and all crates in this workspace
- Python SDK (`sdks/python`)
- TypeScript SDK (`sdks/typescript`)
- MCP server (`zorrow mcp`)
- JSON-RPC server (`zorrow serve`)

Out of scope:
- External browsers (Chromium, WebKit) used by CDP/webview backends
- System libraries (OpenSSL, glibc, etc.)
- Agent implementations that consume Zorrow