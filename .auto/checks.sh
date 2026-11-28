#!/bin/bash
# Correctness: unit tests + rnkf output must byte-match reference nkf on all bench cases.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo test --lib -q 2>&1 | tail -3
cargo test --lib -q 2>&1 | grep -q "test result: ok" || { echo "UNIT TESTS FAILED"; exit 1; }

python - <<'EOF'
import subprocess, sys
line='こんにちは世界、これはテストです。The quick brown fox jumps over the lazy dog.\n'
text=''.join(line for _ in range(4000))
open('.auto/chk_sjis.tmp','wb').write(text.encode('cp932'))
open('.auto/chk_euc.tmp','wb').write(text.encode('euc_jp'))
open('.auto/chk_utf8.tmp','wb').write(text.encode('utf-8'))
open('.auto/chk_crlf.tmp','wb').write(('こんにちは世界\r\n'*2000).encode('cp932'))
open('.auto/chk_jis.tmp','wb').write(('日本語のテキスト\n'*2000).encode('iso2022_jp'))

cases = [
    (['-w', '.auto/chk_sjis.tmp'], ['--to=utf8', '.auto/chk_sjis.tmp']),
    (['-w', '.auto/chk_euc.tmp'],  ['--to=utf8', '.auto/chk_euc.tmp']),
    (['-w', '.auto/chk_jis.tmp'],  ['--to=utf8', '.auto/chk_jis.tmp']),
    (['-s', '.auto/chk_utf8.tmp'], ['--to=sjis', '.auto/chk_utf8.tmp']),
    (['-e', '.auto/chk_sjis.tmp'], ['--to=eucjp', '.auto/chk_sjis.tmp']),
    (['-j', '.auto/chk_utf8.tmp'], ['--to=jis', '.auto/chk_utf8.tmp']),
    (['-w', '-Lu', '.auto/chk_crlf.tmp'], ['--to=utf8', '--line-break=lf', '.auto/chk_crlf.tmp']),
]
fails = 0
for nkf_args, rnkf_args in cases:
    ref = subprocess.run(['./nkf/nkf.exe'] + nkf_args, capture_output=True).stdout
    got = subprocess.run(['./target/debug/rnkf'] + rnkf_args, capture_output=True).stdout
    if ref != got:
        fails += 1
        print(f"MISMATCH nkf {' '.join(nkf_args)} vs rnkf {' '.join(rnkf_args)}: len {len(ref)} vs {len(got)}")
if '--line-break=lf' not in ' '.join(sum((c[1] for c in cases), [])):
    pass
sys.exit(1 if fails else 0)
EOF
