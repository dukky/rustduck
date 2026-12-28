#!/usr/bin/env python3
"""Every engine's own `eval` command (raw net value where it prints one) or `go depth 1` over a list of positions.
static_eval.py IN(.tsv.gz: 2nd column FEN | .jsonl.gz: fen) OUTDIR ENGINE[:d1] ...  One number a line, side to move; - = none (in check)."""
import gzip, json, multiprocessing as mp, os, re, subprocess, sys
# engine: (start of the line with the number, 1 = side to move, 0 = White's view)
FORM = {"stockfish-19": ("NNUE evaluation", 1), "gaia-4.5.2": ("NNUE eval:", 1), "triumviratus-9.0": ("NNUE evaluation", 1),
        "incipit-0.7.0": ("eval", 1), "plentychess-8.0.0": ("", 1), "obsidian-16.0": ("Evaluation:", 0), "clover-9.1": ("", 1)}
NUM = re.compile(r"[+-]?\d+(?:\.\d+)?")


def run(a):
    eng, d1, fens = a
    p = subprocess.Popen(["engines/" + eng], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, bufsize=1 << 16, errors="replace")
    p.stdin.write("setoption name Threads value 1\nsetoption name Hash value 16\nisready\n"); p.stdin.flush()
    while not p.stdout.readline().startswith("readyok"):
        pass
    key, stm = FORM.get(eng, ("eval", 1))
    out = []
    for i in range(0, len(fens), 20):
        ch = fens[i:i + 20]
        for f in ch:
            if d1:
                p.stdin.write(f"ucinewgame\nposition fen {f}\ngo depth 1\n"); p.stdin.flush()
                v = "-"
                while True:
                    l = p.stdout.readline()
                    if not l:
                        raise RuntimeError(eng + " ended")
                    if " score cp " in l: v = l.split(" score cp ")[1].split()[0]
                    elif " score mate " in l: v = "-3000" if " score mate -" in l else "3000"
                    if l.startswith("bestmove"): break
                out.append(v)
            elif eng.startswith("rd"):
                p.stdin.write(f"evalfen {f}\nisready\n")
            else:
                p.stdin.write(f"position fen {f}\neval\nisready\n")
        if d1:
            continue
        p.stdin.flush()
        for f in ch:
            v = "-"
            while True:
                l = p.stdout.readline()
                if not l:
                    raise RuntimeError(eng + " ended")
                if l.startswith("readyok"):
                    break
                if v == "-" and l.startswith(key) and "none" not in l:
                    m = NUM.match(l.strip()) if key == "" else NUM.search(l[len(key):])
                    if m:
                        x = float(m[0])
                        v = str(round(-x if not stm and f.split()[1] == "b" else x))
            out.append(v)
    p.kill()
    return out


if __name__ == "__main__":
    src, dst = sys.argv[1:3]
    ls = gzip.open(src, "rt").read().splitlines()
    fens = [json.loads(l)["fen"] for l in ls] if src.endswith(".jsonl.gz") else [l.split("\t")[1] for l in ls]
    S, N = int(os.environ.get("SHARD", 0)), int(os.environ.get("SHARDS", 1))
    fens = fens[len(fens) * S // N:len(fens) * (S + 1) // N]
    name, k = os.path.basename(src).split(".")[0], 4
    if any(s.startswith("rd11") for s in sys.argv[3:]):  # quiet or not, by our engine
        open("fens.txt", "w").write("\n".join(fens) + "\n")
        o = subprocess.run(["engines/rd11"], input="evalfens fens.txt\nquit\n", capture_output=True, text=True).stdout
        q = [l for l in o.splitlines() if re.fullmatch(r"-?\d+ \d \d", l)]
        assert len(q) == len(fens), (len(q), len(fens))
        gzip.open(f"{dst}/{name}.quiet.{S}.txt.gz", "wt").write("\n".join(q) + "\n")
    for spec in sys.argv[3:]:
        eng, _, d = spec.partition(":")
        parts = [(eng, d == "d1", fens[len(fens) * i // k:len(fens) * (i + 1) // k]) for i in range(k)]
        try:
            with mp.Pool(k) as pool:
                r = sum(pool.map(run, parts, chunksize=1), [])
        except RuntimeError as e:
            print("::error::", e, flush=True); continue
        gzip.open(f"{dst}/{name}.{eng}{'.d1' if d else ''}.{S}.txt.gz", "wt").write("\n".join(r) + "\n")
        print(spec, len(r), "values,", r.count("-"), "without", flush=True)
