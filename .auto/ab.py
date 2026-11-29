#!/usr/bin/env python3
"""Interleaved A/B timing of two rnkf builds on the primary workload.

Machine noise is huge (spawn 4-20 ms, occasional 100 ms stalls), so a single
batch tells nothing. Run A and B alternately N times each and report both mins.
Usage: ab.py a.exe b.exe [extra args...]
"""
import subprocess
import sys
import time

a, b = sys.argv[1], sys.argv[2]
rest = sys.argv[3:] or ["--to=utf8", "./.auto/bench_sjis.tmp"]
n = 14
ta, tb = [], []
for _ in range(n):
    for exe, out in ((a, ta), (b, tb)):
        t0 = time.perf_counter()
        subprocess.run([exe] + rest, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        out.append((time.perf_counter() - t0) * 1000)
ta.sort(); tb.sort()
print(f"A {a}: min {ta[0]:.2f} p50 {ta[n//2]:.2f}")
print(f"B {b}: min {tb[0]:.2f} p50 {tb[n//2]:.2f}")
print(f"delta(min) {tb[0] - ta[0]:+.2f} ms, delta(p50) {tb[n//2] - ta[n//2]:+.2f} ms")
