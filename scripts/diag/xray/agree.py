#!/usr/bin/env python3
"""Do the engine and the trainer give the same evaluations for a net with rows through a blocker?

    python3 scripts/diag/xray/agree.py games.pgn WORKDIR

Takes the embedded net and its relation rows, adds rows of random values for the triples (nothing is trained),
evaluates positions of the games with the engine's test `rel::xray::agreement` and the trainer's `fen-eval`, with
and without the added rows, and prints the differences. Run from the repository root."""
import array, os, random, subprocess, sys
sys.path.insert(0, os.path.dirname(__file__))
from games import games, move, parse

LETTERS = "PNBRQKpnbrqk"
XRAY, COLS = 55296, 512

def fen(b, white):
    rows = []
    for r in range(7, -1, -1):
        row, empty = "", 0
        for f in range(8):
            if (f, r) in b:
                row += (str(empty) if empty else "") + b[(f, r)]
                empty = 0
            else:
                empty += 1
        rows.append(row + (str(empty) if empty else ""))
    return "/".join(rows) + (" w" if white else " b") + " - - 0 1"

def positions(pgn, n):
    out = []
    for start, tokens in games(pgn, 100):
        b, white, ep = parse(start), start.split()[1] == "w", None
        for tok in tokens:
            if tok.startswith("{") or tok[0].isdigit() and tok.endswith(".") or tok in ("1-0", "0-1", "1/2-1/2", "*"):
                continue
            b, ep = move(b, white, tok, ep)
            white = not white
            out.append(fen(b, white))
    return random.Random(1).sample(out, n)

def main():
    pgn, work = sys.argv[1], os.path.abspath(sys.argv[2])
    os.makedirs(work, exist_ok=True)
    fens = f"{work}/fens.txt"
    with open(fens, "w") as f:
        f.write("\n".join(positions(pgn, 2000)) + "\n")
    with open(f"{work}/joined.bin", "wb") as f:
        f.write(open("net/nnue.bin", "rb").read() + open("net/rel.bin", "rb").read())
    pack = ["python3", "scripts/net_pack.py", "--kb", "64", "--hidden", "1024"]
    subprocess.run([*pack, "--unpack", f"{work}/joined.bin", f"{work}/plain.bin"], check=True, capture_output=True)
    rel = open(f"{work}/plain.bin.rel", "rb").read()
    rng = random.Random(2)
    for name, most in (("zero", 0), ("random", 40)):
        with open(f"{work}/{name}.bin", "wb") as f:
            f.write(open(f"{work}/plain.bin", "rb").read())
        with open(f"{work}/{name}.bin.rel", "wb") as f:
            f.write(rel + array.array("h", (rng.randint(-most, most) for _ in range(XRAY * COLS))).tobytes())
        subprocess.run([*pack, f"{work}/{name}.bin", f"{work}/{name}-engine.bin"], check=True, capture_output=True)
    subprocess.run(["cargo", "build", "--release"], cwd="tools/nnue-trainer", check=True, capture_output=True)
    values = {}
    for name in ("zero", "random"):
        env = dict(os.environ, XRAY_NET=f"{work}/{name}-engine.bin", XRAY_FENS=fens)
        out = subprocess.run(["cargo", "test", "--release", "rel::xray::agreement", "--", "--ignored", "--nocapture"], env=env, check=True, capture_output=True, text=True).stdout
        engine = [float(x.rsplit("|", 1)[1]) for x in out.splitlines() if x.startswith("EVAL ")]
        out = subprocess.run(["tools/nnue-trainer/target/release/nnue-trainer", "fen-eval", "--net", f"{work}/{name}.bin", "--fens", fens, "--head", "pairwise-skip", "--buckets", "8", "--king-buckets", "kb64-a", "--rel", "full", "--rel-width", str(COLS), "--xray"], check=True, capture_output=True, text=True).stdout
        trainer = [float(x.rsplit("|", 1)[1]) for x in out.splitlines() if "|" in x]
        assert len(engine) == len(trainer) == 2000, (len(engine), len(trainer))
        d = [abs(a - b) for a, b in zip(engine, trainer)]
        print(f"{name} rows: engine against trainer, mean {sum(d) / len(d):.2f} cp, most {max(d):.2f}")
        values[name] = engine
    print(f"the added rows move the evaluation by {sum(abs(a - b) for a, b in zip(values['zero'], values['random'])) / 2000:.0f} cp on average")

if __name__ == "__main__":
    main()
