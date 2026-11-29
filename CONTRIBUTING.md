# Contributing to Zorrow

Thank you for contributing to Zorrow — the AI-Native Browser Runtime.

## Principles

1. **AI agents first** — Every feature must be usable by an AI agent via MCP, JSON-RPC, or SDK. No human-only UI.
2. **Honest capabilities** — Backends report exactly what they support. `Unsupported` is a valid, expected result — never a bug.
3. **Budgeted by default** — Observations, actions, and resources have explicit limits. No unbounded allocations.
4. **Minimal dependencies** — The text backend has zero external dependencies. New dependencies require strong justification.
5. **No co-authors** — All commits authored by `zelvior` only.

## Getting Started

```bash
# Build
cargo build --release

# Run tests
cargo test --workspace

# Check formatting
cargo fmt --check

# Lint
cargo clippy --workspace -- -D warnings
```

## Architecture Guardrails

- The **Engine Adapter API** (`zorrow-engine-api`) is the only boundary between the runtime and backends. Do not leak backend types into the runtime.
- **Observations** are the primary output. They must be budgeted (`max_bytes`, `max_nodes`, `max_depth`).
- **Actions** return `ActionResult` with `verification` field: `Performed` | `Verified` | `Unsupported` | `Failed`.
- **Capabilities** are reported via `EngineCapabilities` — never hardcode assumptions about what a backend can do.

## Adding a New Backend

1. Implement `EngineAdapter` in a new crate under `crates/zorrow-backend-<name>`
2. Implement all required methods, returning `Unsupported` for unavailable features
3. Implement `EngineCapabilities` honestly — `javascript: "none"`, `screenshots: false`, etc.
4. Register in `zorrow-cli` behind a feature flag or config option
5. Add CI test for the new backend

## Adding a New Observation Mode

1. Add variant to `ObservationMode` in `zorrow-protocol`
2. Add builder in `zorrow-backend-text/src/observe.rs`
3. Handle in MCP tool `page.observe` and JSON-RPC method
4. Update capability matrix

## Adding a New Action

1. Add variant to `Action` enum in `zorrow-protocol` (snake_case, `#[serde(tag="kind", rename_all="snake_case")]`)
2. Handle in `zorrow-backend-text/src/fetch.rs::execute()`
3. Return `ActionResult` with honest `verification`
4. Add convenience helper in SDKs (`click`, `fill`, `evaluateJs`, etc.)

## Testing Requirements

- All new functionality must be testable via MCP/JSON-RPC (agent interfaces)
- No human-only test procedures
- CI runs on every push: fmt, clippy, tests, release build, i686 check

## Commit Style

- One logical change per commit
- Conventional commit prefixes: `feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`
- No "Co-Authored-By" trailers
- Author: `zelvior`

## License

GPL-3.0-or-later. By contributing, you agree your contributions are licensed under the same terms.