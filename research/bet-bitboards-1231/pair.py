# pair.py A B : difference of two arms on the openings that both played
import glob, re, math, sys
def get(a):
    d = {}
    for f in glob.glob("games/%s-[0-9]*.pgn" % a):
        st = int(re.search(r"-(\d+)\.pgn", f)[1]); w = None
        for l in open(f):
            if l.startswith("[Round"): rd = l.split('"')[1].split('.')[0]
            if l.startswith("[White "): w = l.split('"')[1]
            if l.startswith("[Result"):
                r = {"1-0": 1, "0-1": 0, "1/2-1/2": .5}.get(l.split('"')[1])
                if r is not None: d.setdefault((st, rd), []).append(r if w == "arm" else 1 - r)
    return {k: sum(v) / 2 for k, v in d.items() if len(v) == 2}
a, b = get(sys.argv[1]), get(sys.argv[2]); d = [a[k] - b[k] for k in a if k in b]; n = len(d); m = sum(d) / n
s = 1.96 * math.sqrt(sum((x - m) ** 2 for x in d) / (n - 1) / n); print(sys.argv[1], "less", sys.argv[2], "%d openings, %+.1f +-%.1f Elo" % (n, m * 695, s * 695))
