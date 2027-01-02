"""lists.py SOURCES COUNTS COPYLOG: writes old.args and new.args, the two arms' --data lines. Own games are the same chunks in both; the Leela part is two months, read as much in both.

One pass of the loader gives all that an arm reads, and a weight of at most 4 at stride 4 takes no position twice (stream.rs, `visits` and `read`)."""
import re, sys
H = "/home/andreas/rustduck-data/"
srcs = open(sys.argv[1]).read().split()
count = {r[3]: (int(r[0]), int(r[1])) for r in (l.split() for l in open(sys.argv[2])) if len(r) == 4}
new = {}
for l in open(sys.argv[3]):
    if m := re.match(r"(?:\S*/)?(t80-2023-\d\d-\w+\.rfp): (\d+) chunks, (\d+) positions, every checksum right", l):
        new[m[1]] = (int(m[3]), int(m[2]))
assert sorted(new) == ["t80-2023-11-nov.rfp", "t80-2023-12-dec.rfp"], f"no checked copies: {sorted(new)}"
assert not [x for x in srcs if re.search(r"val|2024-03|ls910", x)]
own = [H + x for x in srcs if not x.startswith("t80/")]
old = {H + f"t80/t80-2024-{m}.rfp": count[H + f"t80/t80-2024-{m}.rfp"] for m in ("01-jan", "02-feb")}
OWN, LEELA = 2.50e9, 3.30e9                     # positions read: 43 and 57%
NEED = 5.0e9 / 0.88 + 67108864 + 20e6           # what four epochs take, the filter's 12% and the buffer included
ONE = 1 << 20


def read(files, w):
    """Positions of one pass: each visit of a chunk takes a quarter of it."""
    u, n = round(w * ONE), 0
    for pos, chunks in files:
        v = sum((u + (c * 648055 & ONE - 1)) // ONE for c in range(chunks))
        n += v * (pos / chunks) / 4
    return n, -(-u // ONE)


weight = lambda files, target: round(4 * target / sum(p for p, _ in files), 6)
wo = weight([count[x] for x in own], OWN)
for name, leela in (("old", old), ("new", {"/home/andreas/agent-runs/unseen-0102/" + k: v for k, v in new.items()})):
    wl = weight(leela.values(), LEELA)
    (a, _), (b, most) = read([count[x] for x in own], wo), read(leela.values(), wl)
    assert most <= 4 and wl <= 4, f"{name}: a Leela position would be read twice, weight {wl}"
    assert a + b >= NEED, f"{name}: one pass gives {a + b:.0f}, {NEED:.0f} needed"
    assert abs(b / (a + b) - 0.57) < 0.01
    with open(f"{name}.args", "w") as f:
        f.writelines([f"--data {x} --data-weight {wo}\n" for x in own] + [f"--data {x} --data-weight {wl}\n" for x in leela])
    print(f"{name}: own {a / 1e9:.3f} billion at weight {wo}, Leela {b / 1e9:.3f} at {wl} of {sum(p for p, _ in leela.values()) / 1e9:.3f}, needed {NEED / 1e9:.3f}")
