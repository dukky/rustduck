#!/usr/bin/env python3
"""Engine against trainer for nets with pawn pairs AND the facts of files, written apart from the engine's code for them.

    CARGO_TARGET_DIR=dir python3 scripts/diag/pawn-pairs/agree_files.py WORKDIR [--side right|left] [--n 20000]

From the repository root. The embedded net gets rows that nobody trained: zeros, pairs only, facts only, both. The engine's scores come from its walk `net_points`: games of random moves from the
bench positions and extreme ones, evaluated at random plies, with the turn passed and moves taken back, so from whatever its tables and sums hold by then. The trainer (`fen-eval`) works each position
out from its FEN alone. It knows the two inputs by other code, tested against walks over the board and a fixture. They may differ by the engine's rounding, half a centipawn,
and by what 32-bit floats lose, which grows with the score: 3 millionths of it are allowed (measured before rounding: 0.0015 centipawns below 500, 0.009 at most beyond 5,000).
Controls: each kind of row must move the scores (else nothing was tested), and the trainer with the facts on the WRONG columns must disagree."""
import argparse, os, shutil, subprocess, sys

ap = argparse.ArgumentParser()
ap.add_argument("work"); ap.add_argument("--side", choices=("right", "left"), default="right"); ap.add_argument("--n", type=int, default=20000); ap.add_argument("--cols", default="64"); ap.add_argument("--pieces", action="store_true", help="with the facts of pieces as well (--hot files,king,mob,loose), on the same columns"); ap.add_argument("--only", help="one of zeros, pairs, facts, both (for faults planted on purpose)")
a = ap.parse_args()
work, T = os.path.abspath(a.work), os.environ["CARGO_TARGET_DIR"]
os.makedirs(work, exist_ok=True)
def run(cmd, **env):
    r = subprocess.run(cmd, capture_output=True, text=True, env=dict(os.environ, **env))
    if r.returncode: sys.exit(f"FAILED: {' '.join(cmd)}\n{r.stdout[-1500:]}\n{r.stderr[-3000:]}")
    return r.stdout
run(["cargo", "build", "--release", "--manifest-path", "tools/nnue-trainer/Cargo.toml"])
OTHER = {"right": "left", "left": "right"}[a.side]
if a.pieces: assert a.side == "right"
def make(out, pairs, files, pieces, trainer):
    run([sys.executable, "scripts/diag/pawn-pairs/make_net.py", out, "--set", "near", "--cols", a.cols, "--most", str(pairs), "--files", str(files), "--files-side", a.side, *(["--pieces", str(pieces)] if a.pieces else []), *(["--trainer"] if trainer else [])])
def theirs(fens, side):
    out = run([f"{T}/release/nnue-trainer", "fen-eval", "--net", f"{work}/trainer.bin", "--fens", fens, "--head", "pairwise-skip", "--buckets", "8", "--king-buckets", "kb64-a", "--rel", "full", "--rel-width", "512",
               "--pawn-pairs", "near", "--pair-cols", a.cols, "--hot", "files,king,mob,loose" if a.pieces else "files", "--hot-side", side, *(["--piece-cols", "32"] if a.pieces and side == "right" else [])])
    return [float(x.rsplit("|", 1)[1]) for x in out.splitlines() if "|" in x]
def far(x, y):
    d = [abs(p - q) for p, q in zip(x, y) if abs(p) < 19990]
    return sum(d) / len(d), max(d), len(d)
def covered(fens):
    """What the walk met. A state and its table of 4,096 structures live through all of it."""
    def split(f):
        men = [(c, 8 * (7 - y) + x) for y, row in enumerate(f.split()[0].split("/")) for x, c in enumerate("".join("1" * int(c) if c.isdigit() else c for c in row)) if c != "1"]
        king = {c: s % 8 > 3 for c, s in men if c in "kK"}
        return frozenset(m for m in men if m[0] in "pP"), (king["K"], king["k"])
    s = [split(f) for f in fens]
    seen, old, none, across, back = {}, 0, 0, 0, 0
    for i, x in enumerate(s):
        none += not x[0]
        across += i > 0 and s[i - 1][0] == x[0] and s[i - 1][1] != x[1]
        back += i > 0 and not s[i - 1][0] and bool(x[0])
        old += x in seen and len({k for k, v in seen.items() if v > seen[x]}) >= 1000 if x in seen and i - seen[x] > 1000 else 0
        seen[x] = i
    print(f"covered: {len(seen)} structures with king halves (the table holds 4,096), {none} positions without pawns, {back} times pawns right after none, {across} times a king across the middle, "
          f"{old} structures met again after 1,000 others; {sum(f.split()[3] != '-' for f in fens)} with en passant")
kept, bad, value = [f"{work}/committed.{n}" for n in ("nnue", "rel")], [], {}
# The nets are made before any is put in place: make_net reads the embedded one.
CASES = {"zeros": (0, 0, 0), "pairs": (40, 0, 0), "facts": (0, 60, 0), "both": (40, 60, 0)}
if a.pieces: CASES = {"zeros": (0, 0, 0), "pieces": (0, 0, 60), "both": (40, 60, 60)}
if a.only: CASES = {a.only: CASES[a.only]}
for name, c in CASES.items():
    make(f"{work}/{name}.bin", *c, False); make(f"{work}/{name}-t.bin", *c, True)
for src, to in zip(("net/nnue.bin", "net/rel.bin"), kept): shutil.copyfile(src, to)
try:
    open("net/rel.bin", "wb").close()
    for name in CASES:
        shutil.copyfile(f"{work}/{name}.bin", "net/nnue.bin")
        run(["cargo", "test", "--release", "net_points", "--", "--ignored"], RUSTDUCK_POINTS=f"{work}/{name}.txt", RUSTDUCK_POINTS_N=str(a.n), RUSTDUCK_POINTS_ONE="1")
        lines = [x.split("|") for x in open(f"{work}/{name}.txt")]
        fens, mine = [x[0].strip() for x in lines], [float(x[6]) for x in lines]
        open(f"{work}/fens.txt", "w").write("\n".join(fens) + "\n")
        for end in ("", ".rel"): shutil.copyfile(f"{work}/{name}-t.bin{end}", f"{work}/trainer.bin{end}")
        their = theirs(f"{work}/fens.txt", a.side)
        assert len(mine) == len(their) >= a.n, (len(mine), len(their))
        mean, most, n = far(mine, their); value[name] = (fens, mine)
        print(f"{name}: {n} positions, engine against trainer mean {mean:.3f} cp, most {most:.3f}", flush=True)
        out = sum(abs(x - y) > 0.501 + 3e-6 * abs(x) for x, y in zip(mine, their) if abs(x) < 19990)
        if out: print(f"{name}: {out} positions beyond rounding")
        if out or n < a.n * 0.9: bad.append(name)
        if name == "zeros": covered(fens)
        if name == "both":
            m = far(mine, theirs(f"{work}/fens.txt", OTHER))
            print(f"control, trainer with the facts on the {OTHER} columns: mean {m[0]:.1f} cp, most {m[1]:.0f}")
            if m[0] < 5: bad.append("wrong side not seen")
finally:
    for src, to in zip(("net/nnue.bin", "net/rel.bin"), kept): shutil.copyfile(to, src)
for x, y in () if a.only else (("zeros", "pieces"), ("pieces", "both")) if a.pieces else (("zeros", "pairs"), ("zeros", "facts"), ("pairs", "both"), ("facts", "both")):
    assert value[x][0] == value[y][0], "other positions"
    m = far(value[x][1], value[y][1])[0]
    print(f"{x} -> {y}: the rows move the score by {m:.0f} cp on average")
    if m < 5: bad.append(f"{x} -> {y} hardly moves")
sys.exit("FAILED: " + ", ".join(bad) if bad else None)
