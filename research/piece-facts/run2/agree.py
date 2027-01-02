"""agree.py DIR NAME: the engine's evaluations in DIR/engine.txt against the trainer's in DIR/trainer.txt."""
import sys
w, cpu = sys.argv[1:]
a = [float(l.rsplit("|", 1)[1]) for l in open(w + "/engine.txt") if "EVAL " in l]
b = [float(l.rsplit("|", 1)[1]) for l in open(w + "/trainer.txt") if "|" in l]
if not len(a) == len(b) == 2000:
    sys.exit(f"AGREE {cpu}: {len(a)} and {len(b)} evaluations, not 2000")
# The engine stops at 20,000 centipawns.
d = [abs(x - y) for x, y in zip(a, b) if abs(x) < 19990]
print(f"AGREE {cpu}: {len(d)} positions, mean {sum(d) / len(d):.2f} cp, most {max(d):.2f}")
sys.exit(max(d) > 0.55 or len(d) < 1500)
