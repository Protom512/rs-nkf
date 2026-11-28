#!/bin/bash
# Benchmark: rnkf vs reference nkf 2.1.5 (nkf/nkf.exe) on fixed corpora.
# Primary: rnkf_ms (median wall ms of the sjis->utf8 conversion).
# Secondary: nkf_ms (reference, informational), peak RSS for both.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -q 2>&1 | tail -3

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

# median of 3: "wall_ms peakrss_bytes" via PowerShell Start-Process.
measure() {
  local bin="$1"; shift
  local args="$*"
  powershell.exe -NoProfile -Command "
    \$bins=@(); \$rsss=@()
    for(\$i=0;\$i -lt 3;\$i++){
      \$sw=[Diagnostics.Stopwatch]::StartNew()
      \$p=Start-Process -FilePath '$bin' -ArgumentList '$args' -NoNewWindow -Wait -PassThru
      \$sw.Stop()
      if(-not \$p){exit 1}
      \$bins+=\$sw.Elapsed.TotalMilliseconds
      # PeakWorkingSet64 needs a moment after exit; poll before reading.
      Start-Sleep -Milliseconds 50
      \$rsss+=\$p.PeakWorkingSet64
    }
    \$bins.sort()
    Write-Output ('{0} {1}' -f [math]::Round(\$bins[1],2), ([int](\$rsss | Measure-Object -Maximum).Maximum))
  " 2>/dev/null | tail -1
}

read rnkf_ms rnkf_rss <<< "$(measure ./target/debug/rnkf --to=utf8 .auto/bench_sjis.tmp)"
read nkf_ms nkf_rss <<< "$(measure ./nkf/nkf.exe -w .auto/bench_sjis.tmp)"

echo "METRIC rnkf_ms=$rnkf_ms"
echo "METRIC nkf_ms=$nkf_ms"
echo "METRIC rnkf_peakrss_kb=$((rnkf_rss/1024))"
echo "METRIC nkf_peakrss_kb=$((nkf_rss/1024))"
