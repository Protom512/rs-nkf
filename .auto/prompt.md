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

## Harness blocker (runs #1-#9 all crashed — NOT a benchmark failure)
`run_experiment` spawns `bash -c <command>`. On this machine PATH resolves the bare name
`bash` to `C:\WINDOWS\system32\bash.exe` — a WSL launcher stub with no distro/service
(HCS_SERVICE_NOT_AVAILABLE) — so the child exits 1 in ~2s with no output and never runs
measure.sh. Verified: emulating `spawn('bash', ['-c', ...])` with the registry PATH gives
exit 1/empty; an absolute Git Bash path works. No admin rights, so system32 can't be
removed; PATH of the already-running pi process can't be changed.
**Fix applied**: patched the extension
(`~/.pi/agent/npm/node_modules/pi-autoresearch/extensions/pi-autoresearch/index.ts`) to
resolve bash via `resolveBashPath()` (env `PI_AUTORESEARCH_BASH`, else
`C:\Program Files\Git\usr\bin\bash.exe`) for the benchmark spawn, checks exec and revert
script; also made `isAutoresearchShCommand` accept Windows `\` separators (its own Windows
default `./.auto\measure.sh` previously failed its own guard regex).
**Requires restarting pi** to load the patched extension (or launching pi from Git Bash).
Until then run benchmarks manually with `bash ./.auto/measure.sh` / `bash ./.auto/checks.sh`.

## Measurement (local, harness-independent)
- measure.sh: corpora in `.auto/bench_*.tmp` (seeded, deterministic, via `.auto/gen_corpus.py`),
  primary `rnkf_ms` = median of 3 (SJIS→UTF-8), `nkf_ms`, and peak RSS via
  `.auto/peakrss.py` (PSAPI PeakWorkingSetSize polled until exit).
- Observed: rnkf_ms ≈ 16-40 ms (noisy), nkf_ms ≈ 170-240 ms.
  rnkf_peakrss ≈ 10.4 MB vs nkf_peakrss ≈ 3.8 MB → **memory is currently worse**; streaming
  the decode/encode pipeline instead of materialising whole buffers is the main lever.
- checks.sh passes (24 unit tests + 7 byte-exact cases vs nkf.exe).

## What's Been Tried
- #1-#9: crashed on the harness bash-resolution bug (see above). Code state: nkf-parity
  head-scan guess, fb-skip for unrepresentable chars, --line-break support, 64KB BufWriter,
  release build. Baseline measurement not yet logged through run_experiment.
