#!/usr/bin/env python3
"""score.txt in per cent of our error, one line a net."""
import re
R, p = {}, None
for l in open("score.txt"):
    if l.startswith("## "): p = l.split()[1].strip(":")
    c = [x.strip() for x in l.strip().strip("|").split("|")]
    if p and c[0] == "**ours**": base = [float(x) for x in c[1:] if x]
    elif p and re.match(r"[a-z]+-[-a-z0-9.]+$", c[0]) and len(c) > 10 and "[" in c[1]:
        f = lambda i: [100 * float(x) / base[i - 1] for x in re.findall(r"[+-]?\d+\.\d", c[i])]
        R.setdefault(c[0], {})[p] = (f(1), f(13) if p == "games" else None)
    m = re.match(r"  (\S+): ([\d.]+)% \(([+-][\d.]+) \[([^\]]+)\]", l)
    if m and p and m[1] in R: R[m[1]][p] += (m[3] + " [" + m[4] + "]",)
s = lambda v: f"{v[0]:+.0f}% [{v[1]:+.0f}, {v[2]:+.0f}]"
for e, d in sorted(R.items(), key=lambda x: x[1]["lc0"][0][0]): print("|", e, "|", s(d["lc0"][0]), "|", s(d["games"][0]) if "games" in d else "", "|", s(d["games"][1]) if "games" in d else "", "|", d["games"][2] if "games" in d else "", "|")
