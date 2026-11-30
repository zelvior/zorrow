# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

**Zorrow** is an AI-native, headless *agent* browser runtime — not a human-facing browser.
It fetches pages, parses HTML5, and emits compact, byte-budgeted, machine-readable
"observations" that AI agents consume over MCP, JSON-RPC, the CLI, or the Python/TypeScript
SDKs. One guiding principle: **maximum useful capability per megabyte of RAM and CPU
cycle**, and **honest capability reporting** — a backend reports exactly what it supports
and fails loudly (`Unsupported`) instead of silently degrading.

The full product story lives in `README.md`; the layered design in
`docs/architecture/overview.md` and `docs/roadmap.md`. This file is the
operate-the-repo quick reference, not a restatement of those.

## Common commands

All Rust is a Cargo workspace (10 default members, 1 excluded). Toolchain is pinned to
**1.100.1** by `rust-toolchain.toml` — use that version, not a newer host default.

```bash
cargo build --release                      # the zorrow binary -> target/release/zorrow
cargo test --workspace                     # run everything
cargo test -p zorrow-cli snapshot_semantic_end_to_end   # run a single test (filter by name)
cargo test -p zorrow-backend-text                        # just one crate's tests
cargo clippy --workspace --all-targets -- -D warnings   # CI's lint gate
cargo fmt --all                             # CI auto-fixes and auto-commits fmt drift
cargo check --target i686-unknown-linux-gnu --workspace  # legacy 32-bit compatibility check
```

Drive the built binary (no network needed for `info`/`capabilities`):

```bash
./target/release/zorrow info | capabilities
./target/release/zorrow fetch https://example.com
./target/release/zorrow snapshot https://example.com --mode semantic   # all 6 modes: semantic|dom|text|accessibility|network|diff
echo '{"jsonrpc":"2.0","id":1,"method":"page.open","params":{"url":"https://example.com"}}' | ./target/release/zorrow serve   # JSON-RPC 2.0 over stdio
echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{...}}'   | ./target/release/zorrow mcp                          # MCP over stdio
cargo run -p zorrow-backend-text --example offline_snapshot   # network-free parse+observe demo
```

The CLI integration tests (`crates/zorrow-cli/tests/cli.rs`) are **hermetic**: they spin
up a local `TcpListener` on an ephemeral port and point the binary at it — no external
network. Follow that pattern when adding end-to-end tests.

## Environment gotchas (read before assuming a build fails)

- **This is a 32-bit host** (`i686-unknown-linux-gnu`, an Intel Atom / 2 GB box) — the
  project's reference legacy target. Default builds here are i686, not the x86_64 that
  CI uses. Don't be surprised by 32-bit-only failures.
- **`unsafe_code` is forbidden at the workspace level** (`[workspace.lints.rust] unsafe_code = "forbid"`
  in `Cargo.toml`). Every crate inherits it. Write safe Rust; if a task truly needs
  `unsafe`, that is a design problem to flag, not something to sneak past the lint.
- **Release profile is size-obsessed**: `opt-level="z"`, LTO, `codegen-units=1`,
  `strip=symbols`, `panic=abort`. The binary stays ~2.5 MiB. Don't "fix" these flags.
- **The `zorrow-quickjs-bridge` `quickjs` feature is default-off.** Its rquickjs/QuickJS-NG
  C engine does not compile on this host's gcc 7.5, so the default build is engine-free
  (`NoopBridge`). Building with `--features quickjs` requires a modern C toolchain; it is
  *not* expected to pass on this machine. The default `cargo test`/`build` must stay green.
- **`zorrow-backend-webview` is excluded** from the workspace (`exclude = [...]` in the
  root `Cargo.toml`) because it needs system `webkit2gtk`. To work on it, add it to
  `members` after installing the system lib. `zorrow-backend-cdp` *is* a member and builds.

## Architecture: the big picture

The layers are deliberate and have **hard boundaries**. Read `docs/architecture/overview.md`
for the contract rules; the load-bearing ones:

- **`zorrow-engine-api::EngineAdapter` is the *only* boundary between the runtime and any
  backend.** GUI/agent/runtime code may depend on this trait and never on a concrete
  backend. Do not leak `TextBackend`/`CdpBackend` types above it.
- **`zorrow-core` must stay tiny** — it is linked into every crate, including the
  legacy 32-bit targets. Errors (`ZorrowError`), `RuntimeConfig` (all resource budgets),
  `PlatformInfo` (compile-time build facts), `CookieJar`, and the `clamp_text`/`normalize_text`
  byte-budget helpers live here. No heavy deps allowed.
- **Data flow for the shipping `text` backend:**
  `url` (ureq/rustls, redirect + byte-capped) → `html5ever` tree builder into
  `zorrow-dom`'s **owned compact `Document`** → `zorrow-backend-text/src/observe.rs`
  builders (pure functions over the parsed tree) → `zorrow-protocol` `Observation` →
  CLI / JSON-RPC / MCP / SDKs. "Parse once, observe many."
- **`zorrow-dom` owns its DOM on purpose** (Phase 6, started small): it implements
  html5ever's `TreeSink` so Zorrow has its own compact tree rather than an external
  DOM crate. **Every walker is iterative** — the tests explicitly push 5,000 nested
  divs to prove adversarial pages can't overflow the stack. Keep walkers iterative.
- **`zorrow-runtime` is the multi-context session layer** (tokio + uuid): isolated
  contexts each with their own cookies / IndexedDB / history / pages. This is where the
  sync `EngineAdapter` gets wrapped in `Arc<Mutex<…>>` per context.
- **Agent interfaces sit on top**: `zorrow-mcp` (MCP stdio, 11 tools), `zorrow-cli`
  (`serve` = JSON-RPC 2.0 stdio, `mcp`, `fetch`, `snapshot`, `info`, `capabilities`).
  SDKs in `sdks/` are thin MCP-client wrappers (Python `mcp` pkg, TS
  `@modelcontextprotocol/sdk`).

## Contract rules that are easy to violate

- **Honest reporting.** A capability a backend can't do is `Support::None` / `false` /
  omitted from `observation_modes`, and an unsupported request returns
  `ZorrowError::Unsupported`. Never emit degraded output to look functional. New
  observation modes / actions must be added to the protocol *and* reflected in the
  backend's `EngineCapabilities` and in the CLI + MCP tool schemas.
- **Stable refs within a revision.** Element refs (`h1`, `l3`, `f2n4`, …) are valid
  only within one document revision; navigation bumps the revision and invalidates them.
  The text backend's `execute` simulates a handful of JS reads (`document.title`,
  `location.href`, `document.body.innerText`, `document.documentElement.outerHTML`) from
  the parsed DOM/URL — this is a *workaround, not a JS engine*, and is reported as
  `js_evaluation: false`. Don't extend the fake into a real eval; that's what the
  CDP/webview/quickjs backends are for.
- **MCP wire format is camelCase** (`protocolVersion`, `inputSchema`, `serverInfo`…) and
  `ServerCapabilities.tools`/`.resources` must be JSON **objects**, not booleans — real
  MCP clients validate the `initialize` handshake against this. There are regression tests
  for it in `zorrow-mcp`; keep them passing when you touch the envelope types.
- **Budgets are explicit.** Every observation carries `max_bytes`/`max_nodes`/`max_depth`
  (defaults in `SnapshotRequest` and `RuntimeConfig`). Empty fields are omitted from JSON
  on purpose (a simple page yields hundreds of bytes, not megabytes).

## Project conventions

- **Commits:** one logical change, conventional prefix (`feat:` / `fix:` / `docs:` /
  `chore:` / `refactor:` / `test:`). Per `CONTRIBUTING.md` and `AGENTS.md`, author is
  `zelvior` and **no co-author trailers** — match that when committing.
- **New backend:** implement `EngineAdapter` in `crates/zorrow-backend-<name>`, report
  capabilities honestly, register behind a feature/config, add a hermetic CI test.
- **New observation mode / action:** add the variant in `zorrow-protocol`
  (`ObservationMode` / `Action`, snake_case `#[serde(tag="kind")]`), implement the
  builder in `zorrow-backend-text/src/observe.rs`, wire it through the MCP `page.observe`
  / JSON-RPC handlers, and update the capability matrix + docs.
