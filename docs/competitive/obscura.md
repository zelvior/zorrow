# Competitive context: Obscura

Fact-checked 2026-11-28 from the public repository
(`h4ckf0r0day/obscura`, its README and repo metadata). Numbers are their
self-reported claims unless marked as repo metadata.

## What Obscura is

- Rust headless browser engine for AI agents and web scraping; Apache-2.0.
- Repo metadata: ~37.8k stars, ~3.0k forks, created 2026-04, very active
  (~1.9k commits), backed by sponsors and an upcoming hosted cloud offering.
- Own engine components (parsing/layout/rendering per their `render-repros`
  and commit history), real JavaScript via **V8**, CDP server, Puppeteer/
  Playwright compatibility, MCP bridge, SSRF gate, Docker distribution.
- Self-reported benchmarks: ~30 MB memory, ~70 MiB binary, 85 ms page load.
  *(Self-reported; not independently verified.)*

## Published platform support (the structural boundary)

| Platform | Obscura | Zorrow goal |
|---|---|---|
| Linux x86_64 (glibc 2.35+) | ✅ | ✅ |
| Linux aarch64 | ✅ | ✅ |
| macOS x86_64 / aarch64 | ✅ | planned |
| Windows x86_64 | ✅ | planned |
| Windows x86 (32-bit) | ❌ ("no 32-bit build") | 🎯 target |
| Windows 7 / XP | ❌ | 🎯 target |
| Linux i386 / ARMv7 / legacy glibc | ❌ | 🎯 target |

V8 and the glibc floor make Obscura's boundary structural, not accidental:
supporting 32-bit and pre-2013 Windows means abandoning V8. Zorrow's agent
path does not depend on V8 (QuickJS-NG is the planned engine, ~1 MB class),
which is precisely what makes the legacy lane feasible.

## Where Zorrow does not compete

- **Stealth/anti-detect scraping.** Obscura sells anti-detect transport and
  proxies. Zorrow is privacy-first and does not build evasion features; we
  are a browser runtime, not a scraping weapon.
- **Hosted cloud browser.** Different business; Zorrow stays open, self-hosted.

## Where Zorrow competes

1. **Legacy and low-resource hardware** (the lane Obscura cannot follow into
   without dropping V8): Windows 7/XP, 32-bit, ARMv7, old Linux.
2. **A human-facing browser**, not headless-only (Phase 3 GUI).
3. **Byte-budgeted, revision-aware observation protocol** as a first-class
   contract — not an afterthought bolted onto CDP.
4. **Full product openness** under GPL-3.0 with honest capability reporting
   and measured (never claimed) performance numbers.

## Honest assessment

Obscura has a months-long head start on the headless-agent niche and far more
community momentum. Racing them at scraping/stealth would be irrational.
Zorrow's plan is to be the best runtime for agents *and* humans on constrained
and legacy platforms — a gap their architecture structurally cannot close —
while matching their core observation ergonomics where it matters (compact
snapshots, refs, verified actions).
