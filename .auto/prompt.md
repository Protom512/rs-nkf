# Autoresearch: rnkf — same output as nkf, lower time and memory

## Objective
`rnkf` (Rust) must byte-for-byte match reference `nkf 2.1.5` (`nkf/nkf.exe`) on the benchmark
workloads while using less wall time and less peak memory. Reference binary: `./nkf/nkf.exe`.

Workload (fixed, deterministic; rebuilt by measure.sh):
- Primary: ~3.1 MB Shift_JIS mixed JA/EN text → UTF-8 (`rnkf --to=utf8`, nkf `-w`).
- checks.sh also compares: euc→utf8, jis→utf8, utf8→sjis, sjis→euc, utf8→jis, CRLF+--line-break=lf.

## Metrics
- **Primary**: `rnkf_ms` (ms, lower better) — median of 3 runs.
- **Secondary**: `nkf_ms` (reference cost, do not game it), `rnkf_peakrss_kb`, `nkf_peakrss_kb`.

## How to Run
`./.auto/measure.sh` — outputs `METRIC name=number` lines. Checks: `./.auto/checks.sh` (byte-equality with nkf + unit tests).

## Files in Scope
- `src/lib.rs` — Args, process pipeline (read → guess → decode → line-break → encode → write)
- `src/guess.rs` — encoding detection (must pick same encoding as nkf for corpora)
- `src/encoding.rs` — name→Encoding mapping
- `src/config.rs`, `src/main.rs`, `src/error.rs`
- `.auto/measure.sh`, `.auto/checks.sh` may gain instrumentation but must stay honest.

## Off Limits
- `nkf/` (reference sources + binary) — never modify the reference.
- Benchmark corpora semantics in measure.sh (no shrinking/simplifying workloads).
- Do not make rnkf skip conversion work or special-case the bench file contents. No cheating.

## Constraints
- checks.sh must pass: unit tests green AND byte-exact match with nkf on all 7 cases.
- No new crates beyond existing deps (anyhow, clap, encoding_rs, log, env_logger, thiserror) unless clearly justified.
- Output must equal nkf's DEFAULT line-ending behavior on Windows build of nkf as shipped (`nkf.exe` emits CRLF passthrough; checks use -Lu case explicitly).

## Key parity facts discovered
- rnkf stdout previously printed "rnkf process completed." — removed (polluted output).
- nkf drops unrepresentable chars when encoding (`--fb-skip` default); rnkf must not error.
- SJIS↔UTF-8: encoding_rs SHIFT_JIS = Windows-31J; SJIS bytes 90A2 8AE6 decode as 世頑 (CP932), matches nkf.
- guess: valid UTF-8 must beat SJIS/EUC byte-pair scores (UTF-8 continuation bytes look like SJIS pairs). ESC in input rules out UTF-8.
- Multiple files share ONE guess over concatenated input (nkf-like, P1/P2 decisions).

## What's Been Tried
(baseline pending — first run establishes it)
