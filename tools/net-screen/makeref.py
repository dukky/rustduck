#!/usr/bin/env python3
"""Reference positions for scripts/net_screen.py: how nets rank moves, judged by deeper searches of one engine.

    makeref.py <engine> <book.epd> <out prefix> <seed> <games>
Plays games from the book at 10,000 nodes a move, samples quiet-to-move positions (about one in eight), searches each with 300,000
nodes, and every quiet legal move of it (child not in check) with 4,000. Writes 32-byte records (format of nnue-trainer) and .tsv:
  <out>-games.bin  every game position, score = the search's, result = the game's (match-like positions)
  <out>-sib.bin    children of sampled positions, score = the 4,000-node search   (tsv: parent id, 1 if deep best move)
  <out>-line.bin   positions along the deep line, score = the deep search's       (tsv: parent id, ply, 1 if after a capture or in check)
"""
import random, struct, subprocess, sys

P = "pnbrqk"
N = [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)]
B = [(1, 1), (1, -1), (-1, 1), (-1, -1)]
R = [(1, 0), (-1, 0), (0, 1), (0, -1)]


class Pos:
    def __init__(s, fen):
        f = fen.split()
        s.b = [None] * 64
        r, c = 7, 0
        for ch in f[0]:
            if ch == "/":
                r -= 1; c = 0
            elif ch.isdigit():
                c += int(ch)
            else:
                s.b[r * 8 + c] = ch; c += 1
        s.w, s.cast, s.ep = f[1] == "w", f[2], f[3]
        s.half, s.full = int(f[4]), int(f[5])

    def fen(s):
        rows = []
        for r in range(7, -1, -1):
            o, e = "", 0
            for x in s.b[r * 8:r * 8 + 8]:
                if x is None:
                    e += 1
                else:
                    o += (str(e) if e else "") + x; e = 0
            rows.append(o + (str(e) if e else ""))
        return f"{'/'.join(rows)} {'w' if s.w else 'b'} {s.cast} {s.ep} {s.half} {s.full}"

    def capture(s, m):
        a, t = sq(m), sq(m[2:])
        return s.b[t] is not None or (s.b[a] in "Pp" and a % 8 != t % 8)

    def push(s, m):
        q = Pos.__new__(Pos)
        q.b = s.b[:]
        a, t = sq(m), sq(m[2:])
        x = q.b[a]
        cap = s.capture(m)
        if x in "Pp" and a % 8 != t % 8 and q.b[t] is None:
            q.b[a // 8 * 8 + t % 8] = None
        q.b[a] = None
        q.b[t] = (m[4].upper() if s.w else m[4]) if len(m) > 4 else x
        if x in "Kk" and abs(a - t) == 2:
            ra, rt = (a + 3, a + 1) if t > a else (a - 4, a - 1)
            q.b[rt], q.b[ra] = q.b[ra], None
        lost = {0: "Q", 7: "K", 4: "KQ", 56: "q", 63: "k", 60: "kq"}
        q.cast = "".join(c for c in s.cast if c not in lost.get(a, "") + lost.get(t, "")) or "-"
        q.ep = "-"
        if x in "Pp" and abs(a - t) == 16:
            for d in (-1, 1):
                if 0 <= t % 8 + d < 8 and q.b[t + d] == ("p" if s.w else "P"):
                    q.ep = "abcdefgh"[t % 8] + str((a + t) // 2 // 8 + 1)
        q.w = not s.w
        q.half = 0 if cap or x in "Pp" else s.half + 1
        q.full = s.full + (not s.w)
        return q

    def check(s):
        k = s.b.index("K" if s.w else "k")
        low = str.upper if not s.w else str.lower
        r, c = divmod(k, 8)
        at = lambda i, j: s.b[i * 8 + j] if 0 <= i < 8 and 0 <= j < 8 else None
        if any(at(r + i, c + j) == low("n") for i, j in N):
            return True
        d = 1 if s.w else -1
        if any(at(r + d, c + j) == low("p") for j in (-1, 1)):
            return True
        for dirs, kinds in ((B, "bq"), (R, "rq")):
            for i, j in dirs:
                y, z = r + i, c + j
                while 0 <= y < 8 and 0 <= z < 8:
                    x = at(y, z)
                    if x:
                        if x in low(kinds):
                            return True
                        break
                    y += i; z += j
        return False

    def rec(s, score, res):
        """score side to move's view, res White's (0, 1, 2 halves)."""
        occ, nib, n = 0, bytearray(16), 0
        for i, x in enumerate(s.b):
            if x:
                occ |= 1 << i
                nib[n // 2] |= (P.index(x.lower()) | (8 if x.islower() else 0)) << (4 * (n & 1)); n += 1
        sc = max(-32000, min(32000, score if s.w else -score))
        return struct.pack("<Q16shBB4x", occ, bytes(nib), sc, res, 0 if s.w else 1)


def sq(m):
    return "abcdefgh".index(m[0]) + 8 * (int(m[1]) - 1)


class Eng:
    def __init__(s, path):
        s.p = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        s.put("uci", "setoption name Hash value 16", "isready"); s.until("readyok")

    def put(s, *a):
        s.p.stdin.write("\n".join(a) + "\n"); s.p.stdin.flush()

    def until(s, w):
        o = []
        while True:
            l = s.p.stdout.readline()
            if not l:
                raise SystemExit("engine died")
            o.append(l.split())
            if l.startswith(w):
                return o

    def go(s, fen, nodes):
        s.put(f"position fen {fen}", f"go nodes {nodes}")
        sc, best = 0, None
        for l in s.until("bestmove"):
            if l[:1] == ["info"] and "score" in l and "pv" in l and "lowerbound" not in l and "upperbound" not in l:
                i = l.index("score")
                v = int(l[i + 2])
                sc = v if l[i + 1] == "cp" else (30000 if v > 0 else -30000)
            elif l[:1] == ["bestmove"]:
                best = l[1]
        return sc, best

    def moves(s, fen):
        s.put(f"position fen {fen}", "divide 1", "isready")
        return [l[0].rstrip(":") for l in s.until("readyok") if l and len(l[0].rstrip(":")) in (4, 5) and l[0][0] in "abcdefgh" and l[0][1] in "12345678"]


def main():
    eng, book, out, seed, games = Eng(sys.argv[1]), open(sys.argv[2]).read().split("\n"), sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
    rng = random.Random(seed)
    gb, sb, st, lb, lt = (open(out + x, m) for x, m in (("-games.bin", "wb"), ("-sib.bin", "wb"), ("-sib.tsv", "w"), ("-line.bin", "wb"), ("-line.tsv", "w")))
    pid = seed * 1000000
    for g in range(games):
        p = Pos(rng.choice(book).split(";")[0])
        hist, seen, big, res = [], {}, 0, 1
        while True:
            f = p.fen(); key = f.rsplit(" ", 2)[0]
            seen[key] = seen.get(key, 0) + 1
            if seen[key] >= 3 or p.half >= 100 or len(hist) > 300:
                break
            sc, best = eng.go(f, 10000)
            if best in (None, "0000", "(none)"):
                res = (0 if p.w else 2) if p.check() else 1
                break
            hist.append((p, sc, best))
            big = big + 1 if abs(sc) >= 400 else 0
            if big >= 6:                                   # three moves each, as in our matches
                res = 2 if (sc > 0) == p.w else 0
                break
            p = p.push(best)
        for p, sc, best in hist:
            if p.check():
                continue
            gb.write(p.rec(sc, res))
            if abs(sc) > 600 or rng.random() > 1 / 8:
                continue
            pid += 1
            deep, dbest = eng.go(p.fen(), 300000)
            q, d = p, deep
            m = dbest                                      # follow the best line, 10,000 nodes a ply on the warm table
            for k in range(11):
                lb.write(q.rec(d, res)); lt.write(f"{pid}\t{k}\t{int(q.check() or q.capture(m))}\n")
                q, d = q.push(m), -d
                _, m = eng.go(q.fen(), 10000)
                if m in (None, "0000", "(none)"):
                    break
            for m in eng.moves(p.fen()):
                if p.capture(m) or len(m) > 4:
                    continue
                q = p.push(m)
                if q.check():
                    continue
                s, b = eng.go(q.fen(), 4000)
                if b in (None, "0000", "(none)"):
                    continue
                sb.write(q.rec(s, res)); st.write(f"{pid}\t{int(m == dbest)}\n")
        for h in (gb, sb, st, lb, lt):
            h.flush()
        print(g + 1, pid % 1000000, flush=True)


if __name__ == "__main__":
    main()
