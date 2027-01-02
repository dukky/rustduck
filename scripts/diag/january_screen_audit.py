"""Recalculate the January 2 screening rules with the published rounded data."""
from math import log2, sqrt
from pathlib import Path
from statistics import correlation, mean

doc = Path(__file__).resolve().parents[2] / "docs/quick-look-2027-01-02.md"
rows = []
for line in doc.read_text().split("Runs at 1/10 scale")[1].split("Over the seven")[0].splitlines():
    if line.startswith("| ") and "Change" not in line:
        name, first, end, elo = (v.strip() for v in line.strip("|").split("|"))
        rows.append((name, float(first), float(end), float(elo) if elo else None))
assert len(rows) == 8
games = [r for r in rows if r[3] is not None]
assert len(games) == 7


def rms(values):
    return sqrt(mean(x*x for x in values))


def fit(train, col):
    return sum(r[col]*r[3] for r in train)/sum(r[col]**2 for r in train)


print("1/10 first vs end", correlation([r[1] for r in rows], [r[2] for r in rows]),
      "rms change", rms(r[1]-r[2] for r in rows))
for col in (1, 2):
    slope = fit(games, col)
    errs = [r[col]*slope-r[3] for r in games]
    loo = [fit([x for x in games if x != r], col)*r[col] for r in games]
    print("column", col, "r", correlation([r[col] for r in games], [r[3] for r in games]),
          "zero-intercept slope", slope, "fit RMS", rms(errs),
          "leave-one-out RMS", rms(p-r[3] for p, r in zip(loo, games)))
    for pred, row in zip(loo, games):
        print(f"{row[0]:38} predicted {pred:+5.1f} observed {row[3]:+5.1f}")
    pos = [r for r in games if r[3] > 0]
    print("positive results only, descriptive r", correlation([r[col] for r in pos], [r[3] for r in pos]))
for overhead in [4.2, 6.5, 7.7, 10.1]:
    cost = 76*log2(1+overhead/100)
    need = (3+cost)/(25*0.61)
    print(f"time +{overhead}%: cost {cost:.2f}, needed at 512 {need:.3f}%, second seed if first 0.67% {2*need-0.67:.3f}%")


def gate_examples():
    """Run the original reporting scripts against tiny offline fixtures."""
    import array
    import subprocess
    import sys
    import tempfile

    def source(revision, path):
        return subprocess.check_output(["git", "show", f"{revision}:{path}"], text=True)

    tree = "research/table-tree/"
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        for script in ("table.py", "bar.py"):
            (path / script).write_text(source("20eacc54", tree + script))
        blocks = path / "runs/test/blocks"
        blocks.mkdir(parents=True)
        from lanes_gate import main
        sample = path / "validation"
        sample.touch()
        with sample.open("wb") as f:
            f.truncate(160 * 512 * 32)
        for gain, low in [(0.396, False), (0.500, True)]:
            for label in ("H8", "V", "H"):
                for name in ("base", "arm"):
                    values = [1.0] * 160
                    if name == "arm":
                        values = [1.0 - gain/100] * 160
                        if low:
                            # Nine near zero, one large gain.
                            values = [1.0 - 0.004/100] * 144 + [1.0 - 4.964/100] * 16
                    (blocks / f"{name}+s8-s1-100.{label}").write_bytes(array.array("d", values).tobytes())
                    actual = "base" if name == "base" else "lanes128x3h"
                    (blocks / f"{actual}+h512+s8-s1-400.{label}").write_bytes(array.array("d", values).tobytes())
            assert main(blocks, sample, sample) == (0 if low else 1)
            table = subprocess.check_output([sys.executable, "table.py", "test", "base+s8", "arm+s8"],
                                            cwd=path, env={}, text=True)
            (path / "result").write_text(table)
            decision = subprocess.check_output([sys.executable, "bar.py", "result"], cwd=path, text=True)
            print(f"exact {gain}%:", table.splitlines()[0], decision.split(':')[0])
            assert decision.startswith("STOPS HERE" if low else "GOES ON")
        (blocks / "base+h512+s8-s1-400.V").write_bytes(b"truncated")
        try:
            main(blocks, sample, sample)
        except ValueError:
            print("truncated input rejected")
        else:
            raise AssertionError("incomplete data")
        agree = source("9c8c4494", "research/rel-shared-0102/agree.sh")
        line, = [s for s in agree.splitlines() if "cargo test --release embedded_sums" in s]
        fixture = "set -e\ncargo() { echo 'test result: FAILED'; return 101; }\nN=\n"
        out = subprocess.check_output(["bash", "-c", fixture + line + "\necho continued"], text=True)
        print(out.strip())
        assert "continued" in out


if __name__ == "__main__":
    import sys
    if "--fixtures" in sys.argv:
        gate_examples()
