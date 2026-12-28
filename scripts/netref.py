#!/usr/bin/env python3
"""The net from its description (net/desc/*.net): a slow, plain evaluation that every fast one is compared with.

  netref.py check DESC NET            is this file that net, and do its weights fit the king map and the layers named?
  netref.py compare DESC NET POINTS   what a program made of positions (src/net_points.rs), against this evaluation
  netref.py points DESC NET FENS      the same lines from here, for a program that reads them
  netref.py trainer DESC NET EVALS    "FEN | centipawns [| rows | rows]" of the trainer's float evaluation: how far off
  netref.py maps DESC NET MAP...      which of these king maps the weights fit (exit 1 unless exactly DESC's)
  netref.py cardmap DESC              the king map as the card's program reads it (--net NET:@FILE)

`NET` may be NET,ROWS if the relation rows are in a file of their own. A description says which inputs there are, how
their rows are numbered, which columns they add to, and every width, clamp, shift and scale. The kinds of layer are
functions here: a new kind needs a new function. Neuron order, memory layouts and updates are the fast programs' own.
"""
import argparse
import array
import hashlib
import itertools
import math
import operator
import struct
import sys
from pathlib import Path

KINDS = "PNBRQK"
HEADER, REL_HEADER = 8, 16
LINES = [(1, 0), (0, 1), (-1, 0), (0, -1)]
DIAGONALS = [(1, 1), (1, -1), (-1, 1), (-1, -1)]
JUMPS = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)]


def words(line):
    return line.split("#")[0].split()


def pairs(w):
    """`a 1 b 2` as a dictionary."""
    return dict(zip(w[::2], w[1::2]))


class Map:
    """A king map: bands of faced material, each with a block for every king square."""

    def __init__(self, path):
        self.bands, self.fold = [], False
        for w in filter(None, map(words, Path(path).read_text().splitlines())):
            if w[0] == "worth":
                self.worth = {k: int(v) for k, v in pairs(w[1:]).items()}
            elif w[0] == "fold":
                self.fold = w[1] == "yes"
            elif w[0] == "band":
                p = pairs(w[1:])
                self.bands.append((p["queen"], int(p["from"]), []))
            else:
                self.bands[-1][2].extend(map(int, w))
        width = 4 if self.fold else 8
        assert all(len(b[2]) == 8 * width for b in self.bands), f"{path}: a band is not {8 * width} blocks"
        self.blocks = 1 + max(max(b[2]) for b in self.bands)

    def band(self, faced):
        """The band of the kinds of piece a side faces."""
        worth, queen = sum(self.worth.get(k, 0) for k in faced), "yes" if "Q" in faced else "no"
        return max((b for b in self.bands if b[0] in (queen, "any") and b[1] <= worth), key=lambda b: b[1])

    def place(self, king):
        """Where a king's square (seen from its side) stands in a band, and whether files are turned."""
        turned = self.fold and king % 8 > 3
        king ^= 7 if turned else 0
        return king // 8 * (4 if self.fold else 8) + king % 8, turned


class Desc:
    def __init__(self, path):
        path = Path(path)
        self.d = {w[0]: w[1:] for w in map(words, path.read_text().splitlines()) if w}
        d, one = self.d, lambda k: int(self.d[k][0])
        self.columns, self.outputs, self.n1, self.n2 = one("columns"), one("outputs"), one("first"), one("second")
        self.sha, self.form = d["sha256"], d["form"][0]
        self.clamp = tuple(map(int, d["clamp"]))
        self.product, self.first, self.score = pairs(d["product"]), pairs(d["first"][1:]), pairs(d["score"])
        self.linear, self.straight = d["linear"][0] == "yes", d["straight"][0] == "last"
        self.fixed2 = int(pairs(d["second"][1:])["fixed"])
        a, b = d["pieces"].index("order"), d["pieces"].index("columns")
        self.map = Map(path.parent / d["pieces"][1])
        assert d["pieces"][b + 1:] == [f"0-{self.columns - 1}"], "piece rows add to every column"
        square = range(64)
        self.piece_row = numbered(d["pieces"][a + 1:b], {"side": range(2), "kind": KINDS, "square": square}, lambda t: True)
        self.rel_row, self.rel_columns = {}, []
        if d["relations"][0] != "none":
            r = d["relations"]
            a, b, c = r.index("order"), r.index("victims"), r.index("columns")
            self.rel_form = r[1]
            fields = {"side": range(2), "kind": KINDS, "from": square, "to": square, "victim_side": range(2), "victim": r[b + 1]}
            reach = {(s, k, q): {t for t, _ in reached(s, k, q, {}) if k != "P" or 0 < q // 8 < 7} for s in range(2) for k in KINDS for q in square}
            self.rel_row = numbered(r[a + 1:b], fields, lambda t: t["to"] in reach[t["side"], t["kind"], t["from"]])
            for x in r[c + 1:]:
                lo, hi = map(int, x.split("-"))
                self.rel_columns += range(lo, hi + 1)
            assert len(self.rel_row) == int(r[3]), f"{len(self.rel_row)} relations, not {r[3]}"


def numbered(order, fields, exists):
    """Rows in the order named: the last field runs fastest. Keys are in the order of `fields`."""
    names, rows = list(fields), {}
    for t in itertools.product(*(fields[n] for n in order)):
        t = dict(zip(order, t))
        if exists(t):
            rows[tuple(t[n] for n in names)] = len(rows)
    return rows


def reached(side, kind, square, board):
    """The squares a piece attacks on `board` ({square: anything}), and what stands there. Side 0 moves up the board."""
    steps = {"P": [(-1, 1 - 2 * side), (1, 1 - 2 * side)], "N": JUMPS, "B": DIAGONALS, "R": LINES}.get(kind, LINES + DIAGONALS)
    for df, dr in steps:
        f, r = square % 8 + df, square // 8 + dr
        while 0 <= f < 8 and 0 <= r < 8:
            yield 8 * r + f, board.get(8 * r + f)
            if 8 * r + f in board or kind in "PNK":
                break
            f, r = f + df, r + dr


def parse_fen(fen):
    board, w = {}, fen.split()
    for r, row in enumerate(w[0].split("/")):
        f = 0
        for c in row:
            if c.isdigit():
                f += int(c)
            else:
                board[8 * (7 - r) + f] = (int(c.islower()), c.upper())
                f += 1
    return board, int(w[1] == "b")


def f32(x):
    """The nearest 32-bit float. Doing one operation in 64 bits and rounding once gives the 32-bit operation's result."""
    return struct.unpack("f", struct.pack("f", x))[0]


def i16(b):
    a = array.array("h", b)
    if sys.byteorder != "little":
        a.byteswap()
    return a


class Net:
    def __init__(self, desc, net, trusted=False):
        self.d = d = desc
        files = [Path(p).read_bytes() for p in net.split(",")]
        sums = [hashlib.sha256(b).hexdigest() for b in files]
        self.known = sums == d.sha
        if not self.known and not trusted:
            sys.exit(f"not the net described: sha256 {' '.join(sums)}, described {' '.join(d.sha)}")
        n, h = d.map.blocks * len(d.piece_row) * d.columns, d.columns
        layers = d.n1 * h + d.n1 + d.n2 * d.n1 + d.n2 + d.n2 + 1
        rest = 2 * (h + d.outputs * (2 * h + 1 + layers))
        self.shift, self.data, out_shift = 0, files[0], 0
        if d.form == "bytes":
            magic, self.shift, out_shift, zero = struct.unpack_from("<4sBHB", self.data)
            assert magic == b"RDN8" and zero == 0, "not a net with byte rows"
        self.at, self.size = (HEADER, 1) if d.form == "bytes" else (0, 2)
        end = self.at + n * self.size + rest
        a = i16(self.data[end - rest:end])
        assert len(self.data) >= end and len(a) == rest // 2, f"{len(self.data)} bytes, described are {end}"
        self.bias, self.out, self.out_bias = a[:h], a[h:h + 2 * h * d.outputs], a[h + 2 * h * d.outputs:][:d.outputs]
        self.out_scale = [0.5 ** (out_shift >> 2 * b & 3) for b in range(d.outputs)]
        a = a[h + d.outputs * (2 * h + 1):]
        self.layers = [a[b * layers:(b + 1) * layers] for b in range(d.outputs)]
        self.w1, self.tails, self.rows = {}, {}, b""
        self.rel_size = 0
        if d.rel_row:
            self.rows = files[1] if len(files) > 1 else self.data[end:]
            self.rel_size = 1 if d.rel_form == "bytes" else 2
            if d.rel_form == "bytes":  # with a header, checked for its width; whose rows they are the sha256 says
                assert struct.unpack_from("<4sBBHI", self.rows) == (b"RDRL", 1, 0, len(d.rel_columns), len(d.rel_row)), "relation rows: header"
                self.rows = self.rows[REL_HEADER:]
        want = len(d.rel_row) * len(d.rel_columns) * self.rel_size
        assert len(self.rows) == want and (len(files) > 1 or len(self.data) == end + want + (REL_HEADER if self.rel_size == 1 else 0)), "file size"

    def piece(self, row):
        h, s = self.d.columns, self.size
        b = self.data[self.at + row * h * s:self.at + (row + 1) * h * s]
        return array.array("b", b) if s == 1 else i16(b)

    def relation(self, row):
        w = len(self.d.rel_columns) * self.rel_size
        b = self.rows[row * w:(row + 1) * w]
        return array.array("b", b) if self.rel_size == 1 else i16(b)

    def inputs(self, board, side):
        """The rows switched on for `side`: of its pieces, of its relations."""
        d, up = self.d, 56 * side
        king = next(q for q, p in board.items() if p == (side, "K")) ^ up
        place, turned = d.map.place(king)
        block = d.map.band([k for s, k in board.values() if s != side])[2][place]
        turn = up ^ (7 if turned else 0)
        pieces = [block * len(d.piece_row) + d.piece_row[s ^ side, k, q ^ turn] for q, (s, k) in board.items()]
        relations = []
        if d.rel_row:
            for q, (s, k) in board.items():
                for t, v in reached(s, k, q, board):
                    if v and v[1] != "K":
                        relations.append(d.rel_row[s ^ side, k, q ^ turn, t ^ turn, v[0] ^ side, v[1]])
        return sorted(pieces), sorted(relations)

    def accumulator(self, pieces, relations):
        total = [0] * self.d.columns
        for r in pieces:
            total = list(map(operator.add, total, self.piece(r)))
        total = [(x << self.shift) + b for x, b in zip(total, self.bias)]
        if relations:
            extra = [0] * len(self.d.rel_columns)
            for r in relations:
                extra = list(map(operator.add, extra, self.relation(r)))
            for c, x in zip(self.d.rel_columns, extra):
                total[c] += x
        return [((x + 0x8000) & 0xFFFF) - 0x8000 for x in total]

    def small(self, b):
        """Output bucket b's layers: the first one's weights by input, and the floats."""
        if b not in self.tails:
            d, a, h, n1, n2 = self.d, self.layers[b], self.d.columns, self.d.n1, self.d.n2
            step, limit = int(d.first["fixed"]) // int(d.first["weights"]), int(d.first["limit"])
            byte = lambda v: max(-limit, min(limit, (abs(v) + step // 2) // step * (1 if v >= 0 else -1)))
            w = [byte(v) for v in a[:n1 * h]]
            self.w1[b] = [w[i::h] for i in range(h)]
            f = [v / int(d.first["fixed"]) for v in a[n1 * h:n1 * h + n1]] + [v / d.fixed2 for v in a[n1 * h + n1:]]
            cut = list(itertools.accumulate([0, n1, n1 * n2, n2, n2, 1]))
            self.tails[b] = [f[i:j] for i, j in zip(cut, cut[1:])]
        return self.w1[b], self.tails[b]

    def evaluate(self, fen):
        d = self.d
        board, stm = parse_fen(fen)
        rows = [self.inputs(board, s) for s in range(2)]
        lo, hi = d.clamp
        acc = [[lo if x < lo else hi if x > hi else x for x in self.accumulator(*rows[s])] for s in (stm, 1 - stm)]
        b = min(max(len(board) - 2, 0) * d.outputs // 32, d.outputs - 1)
        weights, (b1, w2, b2, w3, b3) = self.small(b)
        # The products, the side to move's first, into the first layer. In integers.
        half, add, shift = d.columns // 2, int(d.product["add"]), int(d.product["shift"])
        x = [(p * q + add) >> shift for a in acc for p, q in zip(a, a[half:])]
        z1 = [0] * d.n1
        for v, w in zip(x, weights):
            if v:
                z1 = [z + v * y for z, y in zip(z1, w)]
        linear = 0
        if d.linear:
            w = self.out[2 * b * d.columns:2 * (b + 1) * d.columns]
            linear = sum(c * c * y for c, y in zip(acc[0] + acc[1], w))
        # 32-bit floats from here on, in this order, no two operations rounded as one.
        inverse = f32(1 / f32(hi * hi / (1 << shift) * int(d.first["weights"])))
        square = lambda v: f32(min(max(v, 0.0), 1.0) ** 2)
        z = [f32(f32(f32(v) * inverse) + y) for v, y in zip(z1, b1)]
        u = [square(v) for v in (z[:-1] if d.straight else z)]
        t = []
        for m in range(d.n2):
            s = b2[m]
            for k, v in enumerate(u):
                s = f32(s + f32(w2[m * d.n1 + k] * v))
            t.append(f32(w3[m] * square(s)))
        while len(t) > 1:  # the first half plus the second
            t = [f32(p + q) for p, q in zip(t, t[len(t) // 2:])]
        out = f32(b3[0] + t[0])
        if d.straight:
            out = f32(out + z[-1])
        # 64-bit floats, then to the nearest, halves away from zero.
        s = {k: int(v) for k, v in d.score.items()}
        whole = abs(linear) // s["one"] * (1 if linear >= 0 else -1)
        exact = ((whole * self.out_scale[b] + self.out_bias[b]) / (s["one"] * s["weights"]) + out) * s["scale"]
        near = math.floor(abs(exact)) + (abs(exact) % 1 >= 0.5)
        score = max(-s["limit"], min(s["limit"], int(math.copysign(near, exact))))
        return {"White's rows": rows[0], "Black's rows": rows[1], "first layer": z1, "linear output": linear,
                "exact score": exact, "score": score, "static score": int(score / s["halved"]), "bucket": b, "stm": stm, "board": board}


STAGES = ["White's rows", "Black's rows", "first layer", "linear output", "exact score", "score", "static score"]


def show(fen, e):
    rows = [" ".join([str(r) for r in p] + [f"r{r}" for r in q]) for p, q in (e[s] for s in STAGES[:2])]
    return " | ".join([fen, *rows, " ".join(map(str, e["first layer"])), str(e["linear output"]), repr(e["exact score"]), str(e["score"]), str(e["static score"])])


def read_point(line):
    fen, w, b, z, linear, exact, score, static = line.split("|")
    rows = lambda t: ([int(x) for x in t.split() if x[0] != "r"], [int(x[1:]) for x in t.split() if x[0] == "r"])
    return fen.strip(), [rows(w), rows(b), [int(x) for x in z.split()], int(linear), float(exact), int(score), int(static)]


def compare(net, lines, every=1):
    """The first stage that differs is where the fault is; the later ones follow from it."""
    wrong, n, seen = dict.fromkeys(STAGES, 0), 0, Seen(net)
    for line in lines[::every]:
        fen, got = read_point(line)
        e, n = net.evaluate(fen), n + 1
        seen.add(e)
        bad = [s for s, g in zip(STAGES, got) if g != e[s]]
        for s in bad:
            wrong[s] += 1
        if bad and max(wrong.values()) <= 3:
            i = STAGES.index(bad[0])
            print(f"  first in {bad[0]}: {fen}\n    described {str(e[bad[0]])[:150]}\n    program   {str(got[i])[:150]}")
    print(f"{n} positions; {seen}")
    print("ALL EQUAL" if not any(wrong.values()) else "DIFFERENT: " + ", ".join(f"{s} {c}" for s, c in wrong.items() if c))
    return not any(wrong.values())


class Seen:
    """What the positions covered."""

    def __init__(self, net):
        self.net, self.buckets, self.sides, self.kings, self.blocks = net, {}, [0, 0], {}, set()
        self.scores, self.most, self.over, self.promoted = set(), 0, 0, 0

    def add(self, e):
        self.buckets[e["bucket"]] = self.buckets.get(e["bucket"], 0) + 1
        self.sides[e["stm"]] += 1
        king = {s: q % 8 > 3 for q, (s, k) in e["board"].items() if k == "K"}
        key = " ".join("e-h" if king[s] else "a-d" for s in (0, 1))
        self.kings[key] = self.kings.get(key, 0) + 1
        self.blocks |= {r // 768 for s in STAGES[:2] for r in e[s][0]}
        n, count = len(e[STAGES[0]][1]), [p for p in e["board"].values()]
        self.most, self.over = max(self.most, n), self.over + (n > 60)
        self.promoted += any(count.count((s, k)) > m for s in (0, 1) for k, m in (("Q", 1), ("R", 2), ("B", 2), ("N", 2)))
        self.scores.add(e["score"])

    def __str__(self):
        return (f"output buckets {[self.buckets.get(b, 0) for b in range(self.net.d.outputs)]}; White, Black to move {self.sides}; kings' halves "
                f"(White, Black) {self.kings}; {len(self.blocks)} of {self.net.d.map.blocks} blocks; more pieces of a kind than a game starts with {self.promoted}; "
                f"relations at most {self.most}, over 60 in {self.over}; {len(self.scores)} different scores")


def fits(net, m):
    """Does the net fit king map `m`? A row that training never met still has the value all blocks started from, so a
    king's square or a kind of piece that a block of the map never sees must have that value, and one it sees often
    another. (rows that are not that value where the map says never, rows that are where it says always)"""
    d, h, per = net.d, net.d.columns, len(net.d.piece_row)
    if m.blocks != d.map.blocks:
        return None
    data = memoryview(net.data)[net.at:]
    row = lambda b, key: bytes(data[(b * per + key) * h * net.size:][:h * net.size])
    start = {}
    for key in {d.piece_row[0, "K", q] for q in range(64)} | {d.piece_row[1, k, q] for k in "NBRQ" for q in range(64)}:
        all_blocks = [row(b, key) for b in range(m.blocks)]
        start[key] = max(set(all_blocks), key=all_blocks.count)
    sees = {}  # block: the kings' squares, and the kinds that can stand opposite
    for queen, first, blocks in m.bands:
        after = min([b[1] for b in m.bands if b[0] == queen and b[1] > first], default=1000)
        for q, b in enumerate(blocks):
            squares, kinds = sees.setdefault(b, (set(), set()))
            squares.add(q // 4 * 8 + q % 4 if m.fold else q)
            kinds |= {k for k, v in m.worth.items() if v < after and (k != "Q" or queen != "no")}
    never = missing = 0
    for b, (squares, kinds) in sees.items():
        for q in range(64):
            key = d.piece_row[0, "K", q]
            trained = row(b, key) != start[key]
            never += trained and q not in squares
            missing += q in squares and not trained and q < 16
        for k in m.worth:
            keys = [d.piece_row[1, k, q] for q in range(64)]
            trained = sum(row(b, key) != start[key] for key in keys)
            never += trained if k not in kinds else 0
            missing += k in kinds and not trained
    return never, missing


def check(net):
    d, ok = net.d, net.known
    print("file: as described" if ok else "file: ANOTHER sha256 than described")
    never, missing = fits(net, d.map)
    print(f"king map: {never} rows trained that it never uses, {missing} untrained that it uses: {'fits' if not never + missing else 'DOES NOT FIT'}")
    has = any(net.out)
    print(f"linear output: {'has' if has else 'has no'} weights, described {'with' if d.linear else 'without'} one: {'fits' if has == d.linear else 'DOES NOT FIT'}")
    return ok and not never + missing and has == d.linear


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=["check", "compare", "points", "trainer", "maps", "cardmap"])
    ap.add_argument("desc")
    ap.add_argument("args", nargs="*")
    ap.add_argument("--any-file", action="store_true", help="also for a file with another checksum (tests of the tool)")
    ap.add_argument("--every", type=int, default=1, help="compare every Nth position")
    a = ap.parse_args()
    d = Desc(a.desc)
    if a.what == "cardmap":
        # ng::Layout: blocks; [faces a queen][faced material] -> band; an addition by all pieces (none); 64 blocks a band.
        print(d.map.blocks)
        for q in ("no", "yes"):
            bands = [max((b for b in d.map.bands if b[0] in (q, "any") and b[1] <= n), key=lambda b: b[1]) for n in range(104)]
            print(*(d.map.bands.index(b) for b in bands))
        print(*[0] * 40)
        for b in d.map.bands:
            print(*(b[2][d.map.place(s)[0]] for s in range(64)))
        return 0
    net = Net(d, a.args[0], a.any_file)
    if a.what == "check":
        return 0 if check(net) else 1
    if a.what == "maps":
        good = [m for m in a.args[1:] if fits(net, Map(m)) == (0, 0)]
        for m in a.args[1:]:
            print(m, fits(net, Map(m)))
        return 0 if good == [str(Path(a.desc).parent / d.d["pieces"][1])] else 1
    lines = [x for x in Path(a.args[1]).read_text().splitlines() if x.strip()]
    if a.what == "compare":
        return 0 if compare(net, lines, a.every) else 1
    if a.what == "points":
        print("\n".join(show(x, net.evaluate(x)) for x in lines))
        return 0
    off, rows_off = [], 0
    for x in lines[::a.every]:
        fen, cp, *rows = x.split("|")
        e = net.evaluate(fen)
        off.append((abs(float(cp) - e["exact score"]), fen))
        mine = [e[STAGES[s]] for s in (e["stm"], 1 - e["stm"])]
        rows_off += bool(rows) and [([int(r) for r in t.split() if r[0] != "r"], [int(r[1:]) for r in t.split() if r[0] == "r"]) for t in rows] != mine
    off.sort()
    print(f"{len(off)} positions: mean {sum(x for x, _ in off) / len(off):.6f}, 95% within {off[len(off) * 95 // 100][0]:.6f}, most {off[-1][0]:.6f} centipawns, at {off[-1][1]}"
          f"; rows: {f'{rows_off} positions differ' if rows else 'not given'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
