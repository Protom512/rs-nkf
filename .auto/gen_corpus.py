#!/usr/bin/env python3
"""Deterministic benchmark corpora (seeded, fixed sizes).

100k lines (~31 MB Shift_JIS): process spawn on this machine costs 4-20 ms, which
drowned the ~1 ms conversion signal at 10k lines. Same content, 10x volume."""
import random
import os

OUT = os.path.dirname(os.path.abspath(__file__))

# Only characters that Shift_JIS (CP932) can actually represent, so the corpus is
# a legal SJIS file (U+4E02, U+4E04, ... are outside CP932).
def _encodable(c):
    try:
        c.encode("cp932")
        return True
    except UnicodeEncodeError:
        return False


KANJI = [c for c in ([chr(c) for c in range(0x4E00, 0x4E10)] + [chr(c) for c in range(0x3042, 0x3050)])
         if _encodable(c)]

EN_WORDS = ["the", "process", "encoding", "conversion", "buffer", "stream", "byte", "shift", "judge"]

def gen_sjis(lines):
    random.seed(42)
    rows = []
    for _ in range(lines):
        ja = "".join(random.choice(KANJI) for _ in range(random.randint(10, 40)))
        en = " ".join(random.choice(EN_WORDS) for _ in range(random.randint(5, 20)))
        rows.append(f"{ja} {en} {random.randint(0, 9999)}")
    with open(os.path.join(OUT, "bench_sjis.tmp"), "wb") as f:
        f.write("\r\n".join(rows).encode("shift_jis"))
    with open(os.path.join(OUT, "bench_utf8.tmp"), "wb") as f:
        f.write("\r\n".join(rows).encode("utf-8"))

def gen_others():
    data = open(os.path.join(OUT, "bench_sjis.tmp"), "rb").read()
    text = data.decode("cp932")
    with open(os.path.join(OUT, "bench_euc.tmp"), "wb") as f:
        f.write(text.encode("euc_jp", errors="ignore"))
    with open(os.path.join(OUT, "bench_jis.tmp"), "wb") as f:
        f.write(text.encode("iso2022_jp", errors="ignore"))
    with open(os.path.join(OUT, "bench_crlf.tmp"), "wb") as f:
        f.write("\n".join(text.splitlines()[:100]).encode("shift_jis"))

if __name__ == "__main__":
    gen_sjis(100000)
    gen_others()
