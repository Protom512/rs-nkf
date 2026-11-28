#!/bin/bash
# Diagnostic trace (harness runs this via `bash -c` and reported crashes with no
# output). Deleted once the harness is known-good.
exec 3>>.auto/trace.tmp
echo "ENTER pid=$$ cwd=$PWD argv0=$0 args=$* path=$PATH" >&3

# Benchmark: rnkf vs reference nkf 2.1.5 (nkf/nkf.exe) on fixed corpora.
# Primary: rnkf_ms (median wall ms of the sjis->utf8 conversion).
# Secondary: nkf_ms (reference, informational), peak working set for both.
#
# Everything runs through python so the measurement does not depend on the shell's
# PATH beyond bash/python/cargo. Wall time is measured in a clean run loop (no
# polling); peak RSS is read from Win32 GetProcessMemoryInfo in separate runs.
set -eu
set -o pipefail 2>/dev/null || true
cd "$(dirname "$0")/.."

echo " AFTER_CD cwd=$PWD python=$(command -v python) cargo=$(command -v cargo)" >&3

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

python - <<'PY'
import subprocess, time, statistics, sys

def median_ms(argv, runs=5):
    times = []
    for _ in range(runs):
        t = time.perf_counter()
        subprocess.run(argv, stdout=subprocess.DEVNULL)
        times.append((time.perf_counter() - t) * 1000)
    return statistics.median(times)

def peak_rss_bytes(argv, runs=2):
    """Max PeakWorkingSetSize (Win32) over `runs` executions; falls back to polling."""
    try:
        import ctypes
        from ctypes import wintypes

        class PMC(ctypes.Structure):
            _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD),
                        ("PeakWorkingSetSize", ctypes.c_size_t), ("WorkingSetSize", ctypes.c_size_t),
                        ("QuotaPeakPagedPoolUsage", ctypes.c_size_t), ("QuotaPagedPoolUsage", ctypes.c_size_t),
                        ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t), ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                        ("PagefileUsage", ctypes.c_size_t), ("PeakPagefileUsage", ctypes.c_size_t)]

        kernel32 = ctypes.windll.kernel32
        psapi = ctypes.WinDLL("psapi")
        QUERY_LIMITED = 0x1000
        best = 0
        for _ in range(runs):
            p = subprocess.Popen(argv, stdout=subprocess.DEVNULL)
            h = kernel32.OpenProcess(QUERY_LIMITED, False, p.pid)
            local = 0
            if h:
                pmc = PMC()
                pmc.cb = ctypes.sizeof(PMC)
                while p.poll() is None:
                    if psapi.GetProcessMemoryInfo(h, ctypes.byref(pmc), pmc.cb):
                        local = max(local, pmc.PeakWorkingSetSize)
                    time.sleep(0.001)
                if psapi.GetProcessMemoryInfo(h, ctypes.byref(pmc), pmc.cb):
                    local = max(local, pmc.PeakWorkingSetSize)
                kernel32.CloseHandle(h)
            p.wait()
            best = max(best, local)
        return best
    except Exception:
        import os, resource
        subprocess.run(argv, stdout=subprocess.DEVNULL)
        return resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss * 1024

rnkf = ['./target/release/rnkf', '--to=utf8', '.auto/bench_sjis.tmp']
nkf = ['./nkf/nkf.exe', '-w', '.auto/bench_sjis.tmp']

print(f"METRIC rnkf_ms={median_ms(rnkf):.2f}")
print(f"METRIC nkf_ms={median_ms(nkf):.2f}")
print(f"METRIC rnkf_peakrss_kb={peak_rss_bytes(rnkf) // 1024}")
print(f"METRIC nkf_peakrss_kb={peak_rss_bytes(nkf) // 1024}")
PY
