# Performance baseline

Spec rule: do not invent benchmarks or claim unmeasured improvements. Every
number below is measured by CI on every push and labeled with its
environment. Empty sections stay empty until measured — no promises, no
extrapolation.

## Release binary size — measured

| What | Value |
|---|---|
| `zorrow` CLI binary (linux x86_64, release profile) | **2,652,984 bytes ≈ 2.53 MiB** |
| Profile flags | `opt-level="z"`, LTO, 1 codegen unit, symbols stripped, `panic="abort"` |
| Where measured | GitHub-hosted `ubuntu-latest` CI runner |
| When | 2026-11-28 (CI step "Measure release binary", `stat -c%s`) |

Context, without apples-to-oranges claims: engines that bundle V8 and a
rendering stack (e.g. Obscura self-reports ~70 MiB) pay for that weight by
design. Zorrow's v0 CLI contains no JS engine and no renderer — the 2.53 MiB
is fetch + HTML5 parsing + observation machinery only. As backends grow, this
file tracks how each capability moves the number.

## Startup — measured

| What | Value |
|---|---|
| `zorrow --version` cold-ish startup, p50 | **2 ms** |
| p95 | **3 ms** |
| Method | 20 consecutive runs per CI push, wall time via `date +%s%N`, median/95th percentile computed from the samples |
| Where measured | GitHub-hosted `ubuntu-latest` CI runner (2-core), 2026-11-28 |

## Idle RAM — pending

Not yet measured. Planned method: `/usr/bin/time -v` max RSS for `snapshot`
against a fixed page corpus, reported alongside observation byte sizes.

## Observation payload sizes — pending

Planned: JSON bytes per mode (semantic / dom / text) against a fixed corpus,
so the "compact observations" claim becomes a measured property, not
marketing.

## Reproducibility

All measurements run in CI on every push (`.github/workflows/ci.yml` →
"Measure release binary"); numbers in this file are updated from those runs.
Hardware is GitHub's shared runners, disclosed here rather than tuned.
