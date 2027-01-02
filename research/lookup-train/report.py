#!/usr/bin/env python3
"""Tables from the run outputs. Std only. python3 report.py OUTDIR"""
import os, sys

def read(name):
    p = os.path.join(sys.argv[1], name + ".txt")
    return [dict(f.split("=", 1) for f in l.split()) for l in open(p)] if os.path.exists(p) else []

def span(rows, k):
    v = [float(r[k]) for r in rows]
    return f"{100*sum(v)/len(v):.1f} ({100*min(v):.1f} to {100*max(v):.1f})"

def group(rows, keys):
    out = {}
    for r in rows:
        out.setdefault(tuple(r.get(k, "") for k in keys), []).append(r)
    return sorted(out.items())

for phase, keys in [("main", ["target", "arm"]), ("repair", ["init", "soft", "temp"]), ("diag", ["init"]), ("extra", ["lr"]), ("catsweep", ["gens", "lr"]), ("cat", ["gens", "shuffle"]), ("cattemp", ["temp"]), ("control", ["target", "arm", "shuffle", "lr"])]:
    print("##", phase)
    for key, rows in group(read(phase), keys):
        line = f"{' '.join(key):28} lr {rows[0]['lr']:6} n={len(rows)} hard test {span(rows, 'test')}"
        if rows[0]["mid_soft"] != "NaN":
            line += f" | at switch: soft {span(rows, 'mid_soft')} hard {span(rows, 'mid_hard')}"
        print(line)
        for r in rows:
            if r["q"] != "-":
                print(f"     seed {r['seed']} test {r['test']} codes used/above 0.1%/share at 0 or 15: q {r['q']} p {r['p']} r {r['r']} m {r['m']}")
