"""Small stdlib board: FEN in and out, SAN and UCI moves, for replaying match games (no engine code)."""
KN = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)]
KG = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)]
SL = {"B": KG[1::2], "R": KG[0::2], "Q": KG}
F = "abcdefgh"
PHASE = {"n": 1, "b": 1, "r": 2, "q": 4}


def sqn(s):
    return F[s % 8] + str(s // 8 + 1)


def phase_of(fen):
    """Pieces left besides pawns and kings, 0..24."""
    return sum(PHASE.get(c.lower(), 0) for c in fen.split()[0])


class Board:
    def __init__(self, fen):
        p = fen.split()
        self.b = [None] * 64
        for r, row in enumerate(p[0].split("/")):
            f = 0
            for ch in row:
                if ch.isdigit():
                    f += int(ch)
                else:
                    self.b[(7 - r) * 8 + f] = ch
                    f += 1
        self.w = p[1] == "w"
        self.cr = "" if p[2] == "-" else p[2]
        self.ep = None if p[3] == "-" else F.index(p[3][0]) + 8 * (int(p[3][1]) - 1)
        self.half = int(p[4]) if len(p) > 4 else 0
        self.full = int(p[5]) if len(p) > 5 else 1

    def own(self, pc, white):
        return pc is not None and pc.isupper() == white

    def attacked(self, sq, by_white):
        f, r = sq % 8, sq // 8
        b = self.b
        for d, k in ((KN, "N"), (KG, "K")):
            k = k if by_white else k.lower()
            for df, dr in d:
                x, y = f + df, r + dr
                if 0 <= x < 8 and 0 <= y < 8 and b[y * 8 + x] == k:
                    return True
        pr = r - 1 if by_white else r + 1
        if 0 <= pr < 8:
            for df in (-1, 1):
                if 0 <= f + df < 8 and b[pr * 8 + f + df] == ("P" if by_white else "p"):
                    return True
        for dirs, kinds in ((SL["R"], "RQ"), (SL["B"], "BQ")):
            for df, dr in dirs:
                x, y = f + df, r + dr
                while 0 <= x < 8 and 0 <= y < 8:
                    pc = b[y * 8 + x]
                    if pc is not None:
                        if self.own(pc, by_white) and pc.upper() in kinds:
                            return True
                        break
                    x, y = x + df, y + dr
        return False

    def in_check(self):
        return self.attacked(self.b.index("K" if self.w else "k"), not self.w)

    def pseudo(self, only=None):
        w, b, out = self.w, self.b, []
        for s, pc in enumerate(b):
            if pc is None or pc.isupper() != w:
                continue
            p, f, r = pc.upper(), s % 8, s // 8
            if only and p != only:
                continue
            if p == "P":
                d, last = (1, 7) if w else (-1, 0)
                t = s + 8 * d
                if b[t] is None:
                    out += [(s, t, q) for q in "QRBN"] if t // 8 == last else [(s, t, None)]
                    if r == (1 if w else 6) and b[t + 8 * d] is None:
                        out.append((s, t + 8 * d, None))
                for df in (-1, 1):
                    if 0 <= f + df < 8:
                        t = (r + d) * 8 + f + df
                        if (b[t] is not None and b[t].isupper() != w) or (t == self.ep and b[t] is None):
                            out += [(s, t, q) for q in "QRBN"] if t // 8 == last else [(s, t, None)]
            elif p in "NK":
                for df, dr in (KN if p == "N" else KG):
                    x, y = f + df, r + dr
                    if 0 <= x < 8 and 0 <= y < 8 and not self.own(b[y * 8 + x], w):
                        out.append((s, y * 8 + x, None))
            else:
                for df, dr in SL[p]:
                    x, y = f + df, r + dr
                    while 0 <= x < 8 and 0 <= y < 8:
                        t = y * 8 + x
                        if self.own(b[t], w):
                            break
                        out.append((s, t, None))
                        if b[t] is not None:
                            break
                        x, y = x + df, y + dr
        k = 4 if w else 60
        if (only in (None, "K")) and b[k] == ("K" if w else "k") and self.cr and not self.attacked(k, not w):
            for flag, rk, path, safe in (("K", k + 3, (k + 1, k + 2), (k + 1, k + 2)), ("Q", k - 4, (k - 1, k - 2, k - 3), (k - 1, k - 2))):
                if (flag if w else flag.lower()) in self.cr and b[rk] == ("R" if w else "r") and all(b[q] is None for q in path) \
                        and not any(self.attacked(q, not w) for q in safe):
                    out.append((k, safe[1], None))
        return out

    def make(self, m):
        s, t, promo = m
        b, pc, w = self.b, self.b[m[0]], self.w
        undo = (list(b), self.w, self.cr, self.ep, self.half, self.full)
        self.half = 0 if pc.upper() == "P" or b[t] is not None else self.half + 1
        if pc.upper() == "P" and t == self.ep:
            b[t - 8 if w else t + 8] = None
        b[t], b[s] = (promo if w else promo.lower()) if promo else pc, None
        if pc.upper() == "K" and abs(t - s) == 2:
            rf, rt = (s + 3, s + 1) if t > s else (s - 4, s - 1)
            b[rt], b[rf] = b[rf], None
        self.ep = (s + t) // 2 if pc.upper() == "P" and abs(t - s) == 16 else None
        for sq, fl in ((0, "Q"), (7, "K"), (56, "q"), (63, "k"), (4, "KQ"), (60, "kq")):
            if s == sq or t == sq:
                self.cr = "".join(c for c in self.cr if c not in fl)
        self.full += not w
        self.w = not w
        return undo

    def unmake(self, u):
        self.b, self.w, self.cr, self.ep, self.half, self.full = u

    def ok(self, m):
        u = self.make(m)
        k = self.b.index("k" if self.w else "K")
        r = not self.attacked(k, self.w)
        self.unmake(u)
        return r

    def legal(self):
        return [m for m in self.pseudo() if self.ok(m)]

    def fen(self):
        rows = []
        for r in range(7, -1, -1):
            s, e = "", 0
            for f in range(8):
                pc = self.b[r * 8 + f]
                if pc is None:
                    e += 1
                else:
                    s += (str(e) if e else "") + pc
                    e = 0
            rows.append(s + (str(e) if e else ""))
        ep = "-"
        if self.ep is not None:
            f, r = self.ep % 8, (4 if self.w else 3)
            if any(0 <= f + d < 8 and self.b[r * 8 + f + d] == ("P" if self.w else "p") for d in (-1, 1)):
                ep = sqn(self.ep)
        return f"{'/'.join(rows)} {'w' if self.w else 'b'} {self.cr or '-'} {ep} {self.half} {self.full}"

    def uci(self, m):
        return sqn(m[0]) + sqn(m[1]) + (m[2].lower() if m[2] else "")

    def from_uci(self, u):
        return (F.index(u[0]) + 8 * (int(u[1]) - 1), F.index(u[2]) + 8 * (int(u[3]) - 1), u[4].upper() if len(u) > 4 else None)

    def san(self, tok):
        tok = tok.rstrip("+#!?")
        if tok[0] in "O0":
            k = 4 if self.w else 60
            return (k, k + 2 if len(tok) == 3 else k - 2, None)
        promo = None
        if "=" in tok:
            tok, promo = tok.split("=")
        p = tok[0] if tok[0] in "NBRQK" else "P"
        body = (tok[1:] if p != "P" else tok).replace("x", "")
        dst = (int(body[-1]) - 1) * 8 + F.index(body[-2])
        dis = body[:-2]
        c = [m for m in self.pseudo(p) if m[1] == dst and m[2] == promo and not any(
            (ch in F and m[0] % 8 != F.index(ch)) or (ch.isdigit() and m[0] // 8 != int(ch) - 1) for ch in dis)]
        if len(c) > 1:
            c = [m for m in c if self.ok(m)]
        if len(c) != 1:
            raise ValueError(f"SAN {tok}: {len(c)} matches in {self.fen()}")
        return c[0]
