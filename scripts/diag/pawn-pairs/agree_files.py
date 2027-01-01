#!/usr/bin/env python3
"""Engine against trainer for nets with pawn pairs AND the facts of files, written apart from the engine's code for them.

    CARGO_TARGET_DIR=dir python3 scripts/diag/pawn-pairs/agree_files.py WORKDIR [--side right|left] [--n 20000]

From the repository root. The embedded net gets rows that nobody trained: zeros, pairs only, facts only, both. The engine's scores come from its walk `net_points`: games of random moves from the
bench positions and extreme ones, evaluated at random plies, with the turn passed and moves taken back, so from whatever its tables and sums hold by then. The trainer (`fen-eval`) works each position
out from its FEN alone. It knows the two inputs by other code, tested against walks over the board and a fixture. They may differ by rounding: at most half a centipawn.
Controls: each kind of row must move the scores (else nothing was tested), and the trainer with the facts on the WRONG columns must disagree."""
import argparse, os, shutil, subprocess, sys

ap = argparse.ArgumentParser()
ap.add_argument("work"); ap.add_argument("--side", choices=("right", "left"), default="right"); ap.add_argument("--n", type=int, default=20000); ap.add_argument("--cols", default="64")
a = ap.parse_args()
work, T = os.path.abspath(a.work), os.environ["CARGO_TARGET_DIR"]
os.makedirs(work, exist_ok=True)
def run(cmd, **env):
    r = subprocess.run(cmd, capture_output=True, text=True, env=dict(os.environ, **env))
    if r.returncode: sys.exit(f"FAILED: {' '.join(cmd)}\n{r.stdout[-1500:]}\n{r.stderr[-3000:]}")
    return r.stdout
run(["cargo", "build", "--release", "--manifest-path", "tools/nnue-trainer/Cargo.toml"])
OTHER = {"right": "left", "left": "right"}[a.side]
def make(out, pairs, files, trainer):
    run([sys.executable, "scripts/diag/pawn-pairs/make_net.py", out, "--set", "near", "--cols", a.cols, "--most", str(pairs), "--files", str(files), "--files-side", a.side, *(["--trainer"] if trainer else [])])
def theirs(fens, side):
    out = run([f"{T}/release/nnue-trainer", "fen-eval", "--net", f"{work}/trainer.bin", "--fens", fens, "--head", "pairwise-skip", "--buckets", "8", "--king-buckets", "kb64-a", "--rel", "full", "--rel-width", "512",
               "--pawn-pairs", "near", "--pair-cols", a.cols, "--hot", "files", "--hot-side", side])
    return [float(x.rsplit("|", 1)[1]) for x in out.splitlines() if "|" in x]
def far(x, y):
    d = [abs(p - q) for p, q in zip(x, y) if abs(p) < 19990]
    return sum(d) / len(d), max(d), len(d)
kept, bad, value = [f"{work}/committed.{n}" for n in ("nnue", "rel")], [], {}
# The nets are made before any is put in place: make_net reads the embedded one.
CASES = {"zeros": (0, 0), "pairs": (40, 0), "facts": (0, 60), "both": (40, 60)}
for name, (p, f) in CASES.items():
    make(f"{work}/{name}.bin", p, f, False); make(f"{work}/{name}-t.bin", p, f, True)
for src, to in zip(("net/nnue.bin", "net/rel.bin"), kept): shutil.copyfile(src, to)
try:
    open("net/rel.bin", "wb").close()
    for name in CASES:
        shutil.copyfile(f"{work}/{name}.bin", "net/nnue.bin")
        run(["cargo", "test", "--release", "net_points", "--", "--ignored"], RUSTDUCK_POINTS=f"{work}/{name}.txt", RUSTDUCK_POINTS_N=str(a.n))
        lines = [x.split("|") for x in open(f"{work}/{name}.txt")]
        fens, mine = [x[0].strip() for x in lines], [float(x[6]) for x in lines]
        open(f"{work}/fens.txt", "w").write("\n".join(fens) + "\n")
        for end in ("", ".rel"): shutil.copyfile(f"{work}/{name}-t.bin{end}", f"{work}/trainer.bin{end}")
        their = theirs(f"{work}/fens.txt", a.side)
        assert len(mine) == len(their) >= a.n, (len(mine), len(their))
        mean, most, n = far(mine, their); value[name] = (fens, mine)
        print(f"{name}: {n} positions, engine against trainer mean {mean:.3f} cp, most {most:.3f}", flush=True)
        if most > 0.505 or n < a.n * 0.9: bad.append(name)
        if name == "both":
            m = far(mine, theirs(f"{work}/fens.txt", OTHER))
            print(f"control, trainer with the facts on the {OTHER} columns: mean {m[0]:.1f} cp, most {m[1]:.0f}")
            if m[0] < 5: bad.append("wrong side not seen")
finally:
    for src, to in zip(("net/nnue.bin", "net/rel.bin"), kept): shutil.copyfile(to, src)
for x, y in (("zeros", "pairs"), ("zeros", "facts"), ("pairs", "both"), ("facts", "both")):
    assert value[x][0] == value[y][0], "other positions"
    m = far(value[x][1], value[y][1])[0]
    print(f"{x} -> {y}: the rows move the score by {m:.0f} cp on average")
    if m < 5: bad.append(f"{x} -> {y} hardly moves")
sys.exit("FAILED: " + ", ".join(bad) if bad else None)
