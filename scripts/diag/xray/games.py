#!/usr/bin/env python3
"""How often relations through one blocker are active and change in real games (docs/xray-inputs.md).

    python3 scripts/diag/xray/games.py games.pgn [games to read]

Stdlib only; the PGN is one of our own match files (SAN, fastchess). Relations are (slider, blocker, target):
the target is the first piece beyond the first piece a bishop, rook or queen meets on a ray."""
import collections, re, sys

START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"
DIAG, LINE = [(1, 1), (1, -1), (-1, 1), (-1, -1)], [(1, 0), (-1, 0), (0, 1), (0, -1)]
RAYS = {"b": DIAG, "r": LINE, "q": DIAG + LINE}
KNIGHT = [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)]

def parse(fen):
    b = {}
    for r, row in enumerate(fen.split()[0].split("/")):
        f = 0
        for ch in row:
            if ch.isdigit():
                f += int(ch)
            else:
                b[(f, 7 - r)] = ch
                f += 1
    return b

def ray(b, s, d):
    """Occupied squares met from s going d, nearest first."""
    f, r = s[0] + d[0], s[1] + d[1]
    while 0 <= f < 8 and 0 <= r < 8:
        if (f, r) in b:
            yield (f, r)
        f, r = f + d[0], r + d[1]

def attacks(b, s, t):
    p = b[s]
    k, df, dr = p.lower(), t[0] - s[0], t[1] - s[1]
    if k == "p":
        return abs(df) == 1 and dr == (1 if p == "P" else -1)
    if k == "n":
        return (df, dr) in KNIGHT
    if k == "k":
        return max(abs(df), abs(dr)) == 1
    for d in RAYS[k]:
        f, r = s[0] + d[0], s[1] + d[1]
        while 0 <= f < 8 and 0 <= r < 8:
            if (f, r) == t:
                return True
            if (f, r) in b:
                break
            f, r = f + d[0], r + d[1]
    return False

def in_check(b, white):
    k = next(s for s, p in b.items() if p == ("K" if white else "k"))
    return any(p.isupper() != white and attacks(b, s, k) for s, p in b.items())

def move(b, white, san, ep):
    """The board after `san`, and the new en passant square."""
    san = san.rstrip("+#!?")
    b = dict(b)
    rank = 0 if white else 7
    if san.startswith("O-O"):
        long = san.startswith("O-O-O")
        b[(2 if long else 6, rank)] = b.pop((4, rank))
        b[(3 if long else 5, rank)] = b.pop((0 if long else 7, rank))
        return b, None
    promo = None
    if "=" in san:
        san, promo = san.split("=")
    kind = san[0] if san[0] in "NBRQK" else "P"
    body = san[1:] if kind != "P" else san
    body = body.replace("x", "")
    to = (ord(body[-2]) - 97, int(body[-1]) - 1)
    dis = body[:-2]
    piece = kind if white else kind.lower()
    found = []
    for s, p in b.items():
        if p != piece or any((c.isdigit() and s[1] != int(c) - 1) or (c.isalpha() and s[0] != ord(c) - 97) for c in dis):
            continue
        if kind == "P":
            step = 1 if white else -1
            if s[0] == to[0]:
                ok = to not in b and (to[1] - s[1] == step or (to[1] - s[1] == 2 * step and (s[0], s[1] + step) not in b and s[1] == (1 if white else 6)))
            else:
                ok = attacks(b, s, to) and (to in b or to == ep)
        else:
            ok = attacks(b, s, to)
        if ok:
            n = dict(b)
            n[to] = n.pop(s)
            if kind == "P" and to == ep and s[0] != to[0]:
                del n[(to[0], s[1])]
            if not in_check(n, white):
                found.append((s, n))
    assert len(found) == 1, (san, found)
    s, n = found[0]
    if promo:
        n[to] = promo if white else promo.lower()
    new_ep = (s[0], (s[1] + to[1]) // 2) if kind == "P" and abs(to[1] - s[1]) == 2 else None
    return n, new_ep

VALUE = {"p": 1, "n": 3, "b": 3, "r": 5, "q": 9, "k": 99}

def relations(b):
    """Today's relations (A, a, V, v) with V no king, and those through one blocker (A, a, B, b, V, v)."""
    rel, xr = set(), set()
    for s, p in b.items():
        k = p.lower()
        if k in RAYS:
            for d in RAYS[k]:
                it = ray(b, s, d)
                x, y = next(it, None), next(it, None)
                if x and b[x].lower() != "k":
                    rel.add((p, s, b[x], x))
                if y:
                    xr.add((p, s, b[x], x, b[y], y))
        else:
            for t, q in b.items():
                if q.lower() != "k" and t != s and attacks(b, s, t):
                    rel.add((p, s, q, t))
    return rel, xr

def what(x):
    """A name for the pattern, for the breakdown only."""
    a, _, blk, _, tgt, _ = x
    own_b, own_t = blk.isupper() == a.isupper(), tgt.isupper() == a.isupper()
    if not own_b and not own_t:
        if tgt.lower() == "k":
            return "absolute pin"
        return "pin or skewer, target worth more than blocker" if VALUE[tgt.lower()] > VALUE[blk.lower()] else "enemy behind enemy, not worth more"
    if own_b and not own_t:
        return "discovered attack or battery (own in front, enemy behind)"
    if own_b:
        return "own behind own (batteries, defence)"
    return "defence through an enemy piece"

# The candidate encodings: each gives a feature, per perspective the same count (measured for one, colours absolute).
def full(x):
    a, s, blk, x_, tgt, t = x
    return (a, s, blk, tgt, t)

ENCODINGS = {
    "slider, blocker, target, both squares of slider and target": full,
    "slider, blocker, target, target square": lambda x: (x[0], x[2], x[4], x[5]),
    "slider, blocker, target, blocker square": lambda x: (x[0], x[2], x[4], x[3]),
    "slider, blocker colour, target, target square": lambda x: (x[0], x[2].isupper(), x[4], x[5]),
}

def games(path, limit):
    text = open(path, encoding="utf-8", errors="replace").read()
    for g in re.split(r"(?m)^(?=\[Event )", text)[1 : limit + 1]:
        head, _, body = g.partition("\n\n")
        fen = re.search(r'\[FEN "([^"]+)"\]', head)
        tokens = re.findall(r"\{[^}]*\}|[^\s{}]+", body)
        yield (fen.group(1) if fen else START + " w KQkq - 0 1"), tokens

def main():
    path, limit = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 300
    n = moves = 0
    active = collections.Counter()
    changed = collections.Counter()
    kinds = collections.Counter()
    hist = collections.Counter()
    for fen, tokens in games(path, limit):
        fields = fen.split()
        b, white, ep, prev, book = parse(fen), fields[1] == "w", None, None, False
        for i, tok in enumerate(tokens):
            if tok.startswith("{") or tok[0].isdigit() and tok.endswith(".") or tok in ("1-0", "0-1", "1/2-1/2", "*"):
                continue
            book = i + 1 < len(tokens) and tokens[i + 1].startswith("{book")
            b, ep = move(b, white, tok, ep)
            white = not white
            if book:
                prev = None
                continue
            rel, xr = relations(b)
            now = {name: collections.Counter(map(f, xr)) for name, f in ENCODINGS.items()}
            now["today's relations"] = collections.Counter(rel)
            n += 1
            active.update({k: sum(v.values()) for k, v in now.items()})
            kinds.update(map(what, xr))
            hist[len(xr)] += 1
            if prev:
                moves += 1
                for k, v in now.items():
                    changed[k] += sum(((v - prev[k]) + (prev[k] - v)).values())
            prev = now
    print(f"{n} positions, {moves} moves, per perspective")
    for k in ["today's relations", *ENCODINGS]:
        print(f"  {k:62s} active {active[k] / n:6.2f}  changed per move {changed[k] / moves:6.2f}")
    at, acc = [], 0
    for c in sorted(hist):
        acc += hist[c]
        at.append((c, acc / n))
    print("  x-rays active: median %d, 99%% at most %d, most %d" % tuple([next(c for c, q in at if q >= w) for w in (0.5, 0.99)] + [max(hist)]))
    for k, v in kinds.most_common():
        print(f"    {v / n:5.2f}  {k}")

if __name__ == "__main__":
    main()
