#!/usr/bin/env python3
"""Do the engine and the trainer give the same evaluations for a net with pawn pairs?

    python3 scripts/diag/pawn-pairs/agree.py WORKDIR [near files direct both both64]

The embedded net with pawn-pair rows of zeros and of random values (nothing is trained), either set, and with those
for the first layer (--pawns-direct); `both`: set near on 64 columns with rows for triples through one blocker, `both64`: these on
64 columns too. They need an engine built for the widths (a net of make_net.py --cols 64 [--xray-cols 64] embedded). Without names the first three. 2,000 positions from
random games. The engine's come from its test `agreement`, the trainer's from `fen-eval`. Run from the repository root."""
import os, subprocess, sys

work = os.path.abspath(sys.argv[1])
os.makedirs(work, exist_ok=True)
run = lambda *a, **k: subprocess.run(a, check=True, capture_output=True, text=True, **k).stdout
target = os.environ.get("CARGO_TARGET_DIR")
trainer = f"{target}/release/nnue-trainer" if target else "tools/nnue-trainer/target/release/nnue-trainer"
run("cargo", "build", "--release", "--manifest-path", "tools/nnue-trainer/Cargo.toml")
for kind in sys.argv[2:] or ("near", "files", "direct"):
    values = {}
    for name, most in (("zero", 0), ("random", 1280 if kind == "direct" else 40)):
        make = [sys.executable, "scripts/diag/pawn-pairs/make_net.py", *(["--direct"] if kind == "direct" else ["--set", "near", "--cols", "64", "--xray", str(most), *(["--xray-cols", "64"] if kind == "both64" else [])] if kind[:4] == "both" else ["--set", kind]), "--most", str(most)]
        run(*make, f"{work}/engine.bin")
        run(*make, f"{work}/trainer.bin", "--trainer")
        out = run("cargo", "test", "--release", "rel::pairs::tests::agreement", "--", "--ignored", "--nocapture", env=dict(os.environ, PAIRS_NET=f"{work}/engine.bin"))
        lines = [x.split("EVAL ", 1)[1].rsplit("|", 1) for x in out.splitlines() if "EVAL " in x]
        with open(f"{work}/fens.txt", "w") as f:
            f.writelines(x[0].strip() + "\n" for x in lines)
        out = run(trainer, "fen-eval", "--net", f"{work}/trainer.bin", "--fens", f"{work}/fens.txt", "--head", "pairwise-skip", "--buckets", "8",
                  "--king-buckets", "kb64-a", "--rel", "full", "--rel-width", "512", *(["--pawns-direct"] if kind == "direct" else ["--pawn-pairs", "near", "--pair-cols", "64", "--xray", *(["--xray-cols", "64"] if kind == "both64" else [])] if kind[:4] == "both" else ["--pawn-pairs", kind]))
        engine, theirs = [float(x[1]) for x in lines], [float(x.rsplit("|", 1)[1]) for x in out.splitlines() if "|" in x]
        assert len(engine) == len(theirs) == 2000, (len(engine), len(theirs))
        # The engine stops at 20,000 centipawns.
        d = [abs(a - b) for a, b in zip(engine, theirs) if abs(a) < 19990]
        print(f"{kind}, {name} rows: engine against trainer in {len(d)} positions, mean {sum(d) / len(d):.2f} cp, most {max(d):.2f}")
        values[name] = engine
    print(f"{kind}: the random rows move the evaluation by {sum(abs(a - b) for a, b in zip(values['zero'], values['random'])) / 2000:.0f} cp on average")
