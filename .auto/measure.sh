#!/bin/bash
# Benchmark: rnkf vs reference nkf 2.1.5 (nkf/nkf.exe) on fixed corpora.
# Primary: rnkf_ms (median wall ms of the sjis->utf8 conversion).
# Secondary: nkf_ms (reference, informational), peak RSS for both.
#
# Timing is measured with python subprocess (process launch overhead ~10 ms, identical
# for both binaries). PowerShell Start-Process costs ~1.0 s per launch, which would
# swamp the measurement, so it is used only for exact PeakWorkingSet64 in a separate run.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -q --release 2>&1 | tail -3

# Deterministic corpora (rebuilt every run; cheap).
python - <<'EOF'
line='こんにちは世界、これはテストです。The quick brown fox jumps over the lazy dog.\n'
text=''.join(line for _ in range(40000))
open('.auto/bench_sjis.tmp','wb').write(text.encode('cp932'))
open('.auto/bench_euc.tmp','wb').write(text.encode('euc_jp'))
open('.auto/bench_utf8.tmp','wb').write(text.encode('utf-8'))
open('.auto/bench_crlf.tmp','wb').write(('こんにちは世界\r\n'*20000).encode('cp932'))
open('.auto/bench_jis.tmp','wb').write(('日本語のテキスト\n'*20000).encode('iso2022_jp'))
EOF

# median wall ms over `runs` executions; output discarded, no polling during the run.
bench_time() {
  python - "$@" <<'PY'
import subprocess, time, statistics, sys
runs = 5
times = []
for _ in range(runs):
    t = time.perf_counter()
    subprocess.run(sys.argv[1:], stdout=subprocess.DEVNULL)
    times.append((time.perf_counter() - t) * 1000)
print(round(statistics.median(times), 2))
PY
}

# exact peak working set, one run, PowerShell polling (does not affect the timing runs)
bench_peakrss() {
  powershell.exe -NoProfile -Command "
    \$p = Start-Process -FilePath '$1' -ArgumentList '$2' -NoNewWindow -PassThru -RedirectStandardOutput 'NUL'
    \$max = 0
    while (-not \$p.HasExited) { \$p.Refresh(); if (\$p.PeakWorkingSet64 -gt \$max) { \$max = \$p.PeakWorkingSet64 }; Start-Sleep -Milliseconds 2 }
    \$p.WaitForExit()
    Write-Output \$max
  " 2>/dev/null | tail -1
}

rnkf_ms=$(bench_time ./target/release/rnkf --to=utf8 .auto/bench_sjis.tmp)
nkf_ms=$(bench_time ./nkf/nkf.exe -w .auto/bench_sjis.tmp)
rnkf_rss=$(bench_peakrss ./target/release/rnkf '--to=utf8 .auto/bench_sjis.tmp')
nkf_rss=$(bench_peakrss ./nkf/nkf.exe '-w .auto/bench_sjis.tmp')

echo "METRIC rnkf_ms=$rnkf_ms"
echo "METRIC nkf_ms=$nkf_ms"
echo "METRIC rnkf_peakrss_kb=$((rnkf_rss/1024))"
echo "METRIC nkf_peakrss_kb=$((nkf_rss/1024))"
