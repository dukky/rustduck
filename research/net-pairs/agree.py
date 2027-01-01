"""agree.py WORKDIR [COLUMNS] [N]: engine against trainer with all pairs, written apart from the engine's code for them. From the repository root,
CARGO_TARGET_DIR set. Random pawn pairs and facts of files as in scripts/diag/pawn-pairs/agree_files.py, and random rows for all pairs, for all ids and for
a list. The engine's scores come from its walk `net_points`. Controls: the rows must move the scores; the trainer with them one column off must disagree."""
import os, random, shutil, struct, subprocess, sys
W, C, N = os.path.abspath(sys.argv[1]), int(sys.argv[2] if len(sys.argv) > 2 else 32), int(sys.argv[3] if len(sys.argv) > 3 else 5000)
T = os.environ["CARGO_TARGET_DIR"]; os.makedirs(W, exist_ok=True); IDS = 883584
def run(cmd, **env):
    r = subprocess.run(cmd, capture_output=True, text=True, env=dict(os.environ, **env))
    if r.returncode: sys.exit(f"FAILED: {' '.join(cmd)}\n{r.stdout[-1500:]}\n{r.stderr[-3000:]}")
    return r.stdout
run(["cargo", "build", "--release", "--manifest-path", "tools/nnue-trainer/Cargo.toml"])
run([sys.executable, "scripts/diag/pawn-pairs/make_net.py", f"{W}/t.bin", "--set", "near", "--cols", "64", "--most", "40", "--files", "60", "--files-side", "right", "--trainer"])
rng = random.Random(9); some = sorted(rng.sample(range(IDS), 200000)); open(f"{W}/some.ids", "wb").write(struct.pack(f"<{len(some)}I", *some))
def theirs(net, more):
    out = run([f"{T}/release/nnue-trainer", "fen-eval", "--net", net, "--fens", f"{W}/fens.txt", "--head", "pairwise-skip", "--buckets", "8", "--king-buckets", "kb64-a", "--rel", "full", "--rel-width", "512",
               "--pawn-pairs", "near", "--pair-cols", "64", "--hot", "files", "--hot-side", "right", *more])
    return [float(x.rsplit("|", 1)[1]) for x in out.splitlines() if "|" in x]
def far(x, y):
    d = [abs(p - q) for p, q in zip(x, y) if abs(p) < 19990]; return sum(d) / len(d), max(d), len(d)
kept = [f"{W}/committed.{n}" for n in ("nnue", "rel")]
for src, to in zip(("net/nnue.bin", "net/rel.bin"), kept): shutil.copyfile(src, to)
bad = []
try:
    for name, rows, ids in (("all", IDS, []), ("list", len(some), [f"{W}/some.ids"])):
        for end in ("", ".rel"): shutil.copyfile(f"{W}/t.bin{end}", f"{W}/{name}.bin{end}")
        open(f"{W}/{name}.bin.ap", "wb").write(bytes((x - 12) & 255 for x in rng.choices(range(25), k=rows * 2 * C)))
        run([sys.executable, "research/net-pairs/join.py", f"{W}/{name}.bin", f"{W}/{name}.joined", str(C), *ids])
        shutil.copyfile(f"{W}/{name}.joined", "net/nnue.bin"); open("net/rel.bin", "wb").close()
        run(["cargo", "test", "--release", "net_points", "--", "--ignored"], RUSTDUCK_POINTS=f"{W}/{name}.txt", RUSTDUCK_POINTS_N=str(N), RUSTDUCK_POINTS_ONE="1")
        lines = [x.split("|") for x in open(f"{W}/{name}.txt")]; mine = [float(x[6]) for x in lines]
        open(f"{W}/fens.txt", "w").write("\n".join(x[0].strip() for x in lines) + "\n")
        more = ["--ap", str(C)] + (["--ap-list", ids[0]] if ids else [])
        their, without, off = theirs(f"{W}/{name}.bin", more), theirs(f"{W}/{name}.bin", []), theirs(f"{W}/{name}.bin", more + ["--ap-at", "264"])
        assert len(mine) == len(their) >= N; m = far(mine, their)
        out = sum(abs(x - y) > 0.501 + 3e-6 * abs(x) for x, y in zip(mine, their) if abs(x) < 19990)
        print(f"{name}: {m[2]} positions, engine against trainer mean {m[0]:.3f} cp, most {m[1]:.3f}, beyond rounding {out}; the rows move the score by {far(mine, without)[0]:.0f}; on other columns {far(mine, off)[0]:.0f}", flush=True)
        if out or m[2] < 0.7 * N or far(mine, without)[0] < 5 or far(mine, off)[0] < 5: bad.append(name)
finally:
    for src, to in zip(("net/nnue.bin", "net/rel.bin"), kept): shutil.copyfile(to, src)
sys.exit("FAILED: " + ", ".join(bad) if bad else None)
