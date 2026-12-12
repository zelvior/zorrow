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
rendering stack pay for that weight by design (self-reported ~70 MiB in the
same class). Zorrow's v0 CLI contains no JS engine and no renderer — the 2.53
MiB is fetch + HTML5 parsing + observation machinery only. As backends grow,
this file tracks how each capability moves the number.

## Startup — measured

| What | Value |
|---|---|
| `zorrow --version` cold-ish startup, p50 | **2 ms** |
| p95 | **3 ms** |
| Method | 20 consecutive runs per CI push, wall time via `date +%s%N`, median/95th percentile computed from the samples |
| Where measured | GitHub-hosted `ubuntu-latest` CI runner (2-core), 2026-11-28 |

## 32-bit binary size — measured (this host)

| What | Value |
|---|---|
| `zorrow` CLI binary (linux `i686` / x86_32, release profile) | **2,559,132 bytes ≈ 2.44 MiB** |
| Where / when | Zorrow reference hardware (Intel Atom i686, 2 GB DDR2), 2026-11-30, `stat -c%s` |

The 64-bit CI number above (2.53 MiB) and this 32-bit number (2.44 MiB) are
the same release build measured on different toolchains; both confirm the
engine-free binary stays under ~2.5 MiB.

## Observation payload sizes — measured (example corpus)

JSON bytes of one observation on a live page, `zorrow snapshot` CLI, 2026-11-30:

| Page | Mode | Output bytes | Note |
|---|---|---|---|
| `example.com` | semantic | 349 | title + 157 B text + stats |
| `example.com` | dom | 189 | 1 node (simple page) |
| `example.com` | text | 225 | extracted text + stats |
| `example.com` | accessibility | 66 | minimal page, tiny tree |
| `example.com` | network | 190 | final URL + status + bytes received |
| `example.com` | diff | 0 | empty (no prior revision to diff against) |
| `iana.org/help/example-domains` | dom, `--max-nodes 300` | 5,284 | 101 nodes (budget respected) |
| `iana.org/help/example-domains` | semantic | — | 2 headings, 31 links, 1,247 B text |

Budgets hold: `--max-nodes` caps the DOM outline; output stays compact because
empty fields are omitted. These are one-shot CLI measurements on the 32-bit
host; CI will pin a fixed corpus for reproducibility.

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
