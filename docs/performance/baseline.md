# Performance baseline

Spec rule: do not invent benchmarks or claim unmeasured improvements. Numbers
below are measured, environment-labeled, and reproducible. Empty sections are
empty until measured — no promises.

## Release binary size

Measured from the CI release build (`opt-level="z"`, LTO fat, 1 codegen unit,
symbols stripped, panic=abort): **pending first CI artifact — will be filled
from the actual artifact, not estimated.**

## Startup (CLI `--version`, cold, sandboxed Linux x86_64)

Pending same artifact.

## Planned measurement discipline

- Startup: 20 cold runs, p50/p95, same machine, disclosed hardware.
- Idle RAM: `/usr/bin/time -v` max RSS of `snapshot` against a fixed corpus.
- Observation sizes: JSON bytes for the corpus fixture, reported per mode.
- Runtime overhead vs. engine/page cost: measured separately per spec §16.

Corpus and methodology land together with the first numbers; nothing in this
file is estimated or extrapolated.
