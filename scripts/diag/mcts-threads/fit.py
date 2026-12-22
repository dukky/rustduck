"""Pool fastchess logs of the same match (NAME-PART-SHARD.log): Elo from the pentanomial counts, 95% interval."""
import collections, math, os, re, sys

tot = collections.defaultdict(lambda: [0] * 5)
for f in sys.argv[1:]:
    m = re.findall(r"Ptnml\(0-2\): \[([\d, ]+)\]", open(f).read())
    if m:
        name = os.path.basename(f)[:-4].rsplit("-", 2)[0]
        tot[name] = [a + int(b) for a, b in zip(tot[name], m[-1].split(","))]
elo = lambda p: -400 * math.log10(1 / min(max(p, 1e-4), 1 - 1e-4) - 1)
for name, c in sorted(tot.items()):
    n = sum(c)
    m = sum(x * k / 4 for k, x in enumerate(c)) / n
    se = math.sqrt(sum(x * (k / 4 - m) ** 2 for k, x in enumerate(c)) / max(1, n - 1) / n)
    print(f"{name}: {2 * n} games, score {m:.4f}, Elo {elo(m):+.0f} [{elo(m - 1.96 * se):+.0f}, {elo(m + 1.96 * se):+.0f}], pairs {c}")
