"""feats.py: written concepts. feats(fen, line) -> dict; own side = side to move ('u'), other side ('t'). Counts for each side, then a few whole-board ones."""
import chess
V = {1: 1, 2: 3, 3: 3, 4: 5, 5: 9, 6: 50}; P, N, B, R, Q, K = range(1, 7)
CEN = [chess.square(f, r) for f in (3, 4) for r in (3, 4)]
pop = chess.popcount
def pins(b, c):
    """(pinned square, square behind, absolute) for pieces of colour c."""
    out = []; occ = b.occupied
    for s in chess.scan_forward(b.occupied_co[not c] & (b.bishops | b.rooks | b.queens)):
        for t in chess.scan_forward(b.attacks_mask(s) & b.occupied_co[c]):
            ray = chess.ray(s, t); x = b.piece_type_at(t)
            beyond = [q for q in chess.scan_forward(ray & occ) if chess.between(s, q) & chess.BB_SQUARES[t]]
            beyond = [q for q in beyond if pop(chess.between(s, q) & occ) == 1]
            if beyond and b.color_at(beyond[0]) == c:
                y = b.piece_type_at(beyond[0])
                if y == K or V[y] > V[x] and (V[y] > V[b.piece_type_at(s)] or not b.attackers_mask(c, beyond[0]) & ~chess.BB_SQUARES[t]): out.append((t, beyond[0], y == K))
    return out
def busy(b, c):
    """{square of a busy defender: squares it alone keeps}, colour c (rules in the document)."""
    k = b.king(c); keeps = {}; att = [s for s in chess.scan_forward(b.occupied_co[c] & ~b.kings) if b.attackers_mask(not c, s)]
    pn = {p[0] for p in pins(b, c)}; out = {}
    for s in att:
        d = [x for x in chess.scan_forward(b.attackers_mask(c, s)) if x != k]
        for x in d:
            if x in pn: out.setdefault(x, set()).add(s)
        if len(d) == 1: keeps.setdefault(d[0], set()).add(s)
    beside = {}
    for s in chess.scan_forward(chess.BB_KING_ATTACKS[k] & ~b.occupied_co[c]):
        if b.attackers_mask(not c, s):
            d = [x for x in chess.scan_forward(b.attackers_mask(c, s)) if x != k]
            if len(d) == 1: beside.setdefault(d[0], set()).add(s)
    for x, g in keeps.items():
        if len(g) >= 2 or x in beside: out.setdefault(x, set()).update(g | beside.get(x, set()))
    return out
def used(b, line):
    """busy piece of either side whose charge is taken within six plies of the line: +1 the opponent's of the side to move, -1 own, 0 none."""
    g = {c: set().union(*busy(b, c).values()) if busy(b, c) else set() for c in (True, False)}; x = b.copy(stack=False); me = b.turn
    for m in line.split()[:6]:
        try: m = x.parse_uci(m)
        except ValueError: break
        if (x.is_capture(m) or m.to_square in g[not x.turn]) and m.to_square in g[not x.turn]: return 1 if x.turn == me else -1
        x.push(m)
    return 0
def side(b, c):
    o = not c; W = c == chess.WHITE; own, opp = b.occupied_co[c], b.occupied_co[o]; pw, op = b.pawns & own, b.pawns & opp; k, ek = b.king(c), b.king(o); f = {}
    rk = lambda s: chess.square_rank(s) if W else 7 - chess.square_rank(s)
    pc = lambda t: list(chess.scan_forward(b.pieces_mask(t, c))); up = 8 if W else -8
    pa = lambda col: [s for s in range(64) if b.attackers_mask(col, s) & b.pawns]
    oppPA = set(pa(o)); ownPA = set(pa(c))
    for t, n in ((P, 'pawn'), (N, 'knight'), (B, 'bishop'), (R, 'rook'), (Q, 'queen')): f[n + 's'] = pop(b.pieces_mask(t, c))
    pn = pins(b, c); f['pinned_to_king'] = sum(p[2] for p in pn); f['pinned_to_piece'] = sum(not p[2] for p in pn); bz = busy(b, c); f['busy_defenders'] = len(bz)
    hang = low = shut = 0; mob = 0
    for t in (N, B, R, Q):
        for s in pc(t):
            at = b.attackers_mask(o, s); de = b.attackers_mask(c, s)
            if at and not de: hang += 1
            elif at and min(V[b.piece_type_at(x)] for x in chess.scan_forward(at)) < V[t]: low += 1
            free = [q for q in chess.scan_forward(b.attacks_mask(s) & ~own) if q not in oppPA and not any(V[b.piece_type_at(x)] < V[t] for x in chess.scan_forward(b.attackers_mask(o, q)))]
            mob += len(free); shut += len(free) <= (1 if t in (N, B) else 2)
    f['hanging'] = hang; f['attacked_by_cheaper'] = low; f['shut_in'] = shut; f['safe_mobility'] = mob
    pas = pas_adv = pas_block = pas_prot = conn = iso = dbl = back = lever = 0; P_ = []
    for s in pc(P):
        fl, r = chess.square_file(s), rk(s); fr = [q for q in chess.scan_forward(op) if abs(chess.square_file(q) - fl) <= 1 and rk(q) > r]
        if not fr:
            pas += 1; P_.append(s); pas_adv += r >= 4; pas_block += bool(chess.BB_SQUARES[s + up] & opp); pas_prot += s in ownPA
        adj = [q for q in chess.scan_forward(pw) if abs(chess.square_file(q) - fl) == 1]
        iso += not adj; dbl += any(chess.square_file(q) == fl and q != s for q in chess.scan_forward(pw)); back += bool(adj) and all(rk(q) > r for q in adj) and (s + up) in oppPA
        lever += bool(b.attacks_mask(s) & op)
    f.update(passed=pas, passed_far=pas_adv, passed_blocked=pas_block, passed_protected=pas_prot, passed_connected=sum(any(abs(chess.square_file(a) - chess.square_file(z)) == 1 and abs(rk(a) - rk(z)) <= 1 for z in P_) for a in P_), isolated=iso, doubled=dbl, backward=back, levers=lever)
    f['breaks'] = sum(1 for s in pc(P) if not chess.BB_SQUARES[s + up] & b.occupied and chess.BB_PAWN_ATTACKS[c][s + up] & op)
    ring = chess.BB_KING_ATTACKS[k] | chess.BB_SQUARES[k]; kf, kr = chess.square_file(k), rk(k)
    f['shield'] = sum(1 for s in pc(P) if abs(chess.square_file(s) - kf) <= 1 and 0 < rk(s) - kr <= 2)
    f['open_files_at_king'] = sum(1 for x in range(max(0, kf - 1), min(7, kf + 1) + 1) if not pw & chess.BB_FILES[x])
    A = set()
    for s in chess.scan_forward(ring): A |= {x for x in chess.scan_forward(b.attackers_mask(o, s)) if b.piece_type_at(x) not in (P, K)}
    f['king_attackers'] = len(A); f['king_ring_hit'] = sum(bool(b.attackers_mask(o, s)) for s in chess.scan_forward(ring)); f['king_ring_weak'] = sum(bool(b.attackers_mask(o, s)) and not b.attackers_mask(c, s) & ~chess.BB_SQUARES[k] for s in chess.scan_forward(ring))
    near = lambda m: sum(V[b.piece_type_at(s)] for s in chess.scan_forward(m & ~b.pawns & ~b.kings) if abs(chess.square_file(s) - kf) <= 2 and abs(rk(s) - kr) <= 4)
    f['outnumbered_at_king'] = max(0, near(opp) - near(own)); f['storm'] = sum(1 for s in chess.scan_forward(op) if abs(chess.square_file(s) - kf) <= 1 and rk(s) - kr <= 3 and rk(s) > kr)
    f['king_walked'] = kr >= 2; f['king_centre'] = 2 <= kf <= 5 and kr <= 1 and bool(b.queens & opp)
    out = lambda s: s in ownPA and rk(s) >= 3 and not any(abs(chess.square_file(q) - chess.square_file(s)) == 1 and rk(q) > rk(s) for q in chess.scan_forward(op))
    f['outpost_knight'] = sum(out(s) for s in pc(N)); f['outpost_bishop'] = sum(out(s) for s in pc(B)); f['rim_knight'] = sum(chess.square_file(s) in (0, 7) for s in pc(N))
    f['bad_bishop'] = sum(sum(1 for q in pc(P) if (chess.square_file(q) + chess.square_rank(q)) % 2 == (chess.square_file(s) + chess.square_rank(s)) % 2 and chess.BB_SQUARES[q + up] & b.occupied) >= 3 for s in pc(B))
    f['rook_open_file'] = sum(not b.pawns & chess.BB_FILES[chess.square_file(s)] for s in pc(R)); f['rook_7th'] = sum(rk(s) >= 6 for s in pc(R))
    f['rook_undeveloped'] = sum(rk(s) == 0 and chess.square_file(s) in (0, 7) for s in pc(R)); f['minor_home'] = sum(rk(s) == 0 for s in pc(N) + pc(B))
    disc = 0
    for s in chess.scan_forward(own & (b.bishops | b.rooks | b.queens)):
        for t in chess.scan_forward(b.attacks_mask(s) & own & ~b.kings):
            z = [q for q in chess.scan_forward(chess.ray(s, t) & opp) if chess.between(s, q) & chess.BB_SQUARES[t] and pop(chess.between(s, q) & b.occupied) == 1]
            disc += any(V[b.piece_type_at(q)] >= max(3, V[b.piece_type_at(s)]) or not b.attackers_mask(o, q) for q in z)
    f['discovery'] = disc
    fk = 0
    for s in pc(N):
        for q in chess.scan_forward(b.attacks_mask(s) & ~own):
            if q in oppPA: continue
            h = [x for x in chess.scan_forward(chess.BB_KNIGHT_ATTACKS[q] & opp) if V[b.piece_type_at(x)] > 3 or not b.attackers_mask(o, x) and b.piece_type_at(x) != P]
            fk += len(h) >= 2
    f['fork_square'] = fk; f['space'] = sum(1 for s in range(64) if 2 <= chess.square_file(s) <= 5 and 3 <= rk(s) <= 4 and s in ownPA); f['centre_pawns'] = sum(bool(pw & chess.BB_SQUARES[s]) for s in CEN)
    f['far_from_king'] = sum(1 for t in (N, B, R, Q) for s in pc(t) if chess.square_distance(s, k) >= 5)
    f['loose'] = sum(not b.attackers_mask(c, s) for t in (N, B, R, Q) for s in pc(t))
    return f
def feats(fen):
    b = chess.Board(fen); u, t = side(b, b.turn), side(b, not b.turn); f = {}
    for k in u: f['u_' + k], f['t_' + k] = u[k], t[k]
    kd = abs(chess.square_file(b.king(True)) - chess.square_file(b.king(False)))
    wb, bb = [list(chess.scan_forward(b.pieces_mask(B, c))) for c in (True, False)]; col = lambda s: (chess.square_file(s) + chess.square_rank(s)) % 2
    f['npm'] = sum(V[t_] * pop(b.pieces_mask(t_, True) | b.pieces_mask(t_, False)) for t_ in (N, B, R, Q)); f['pieces'] = pop(b.occupied); f['queens'] = pop(b.queens)
    f['locked_pawns'] = sum(1 for s in chess.scan_forward(b.pawns & b.occupied_co[True]) if b.pawns & b.occupied_co[False] & chess.BB_SQUARES[s + 8])
    f['kings_opposite_wings'] = int(kd >= 4 and b.queens != 0 and f['npm'] > 30); f['opposite_bishops'] = int(len(wb) == len(bb) == 1 and col(wb[0]) != col(bb[0])); f['pure_opposite_bishops'] = int(f['opposite_bishops'] and not b.knights)
    m = lambda c, t_: pop(b.pieces_mask(t_, c)); us = b.turn; d = {t_: m(us, t_) - m(not us, t_) for t_ in range(1, 6)}; mi = d[N] + d[B]
    f['mat_diff'] = sum(V[t_] * d[t_] for t_ in d); f['pawn_diff'] = d[P]; f['exchange'] = int(d[R] * mi < 0 and abs(d[R]) == 1 and abs(mi) == 1 and d[Q] == 0); f['queen_for_pieces'] = int(d[Q] != 0); f['rook_for_two'] = int(abs(d[R]) == 1 and abs(mi) == 2 and d[R] * mi < 0 and d[Q] == 0); f['piece_for_pawns'] = int(d[R] == 0 == d[Q] and abs(mi) == 1 and mi * d[P] < 0)
    f['bishop_pair_edge'] = int((len(wb) >= 2) != (len(bb) >= 2)); f['knight_vs_bishop'] = int(d[N] * d[B] < 0); f['pawns_gone'] = 16 - pop(b.pawns); f['pawns_one_wing'] = int(b.pawns != 0 and not (b.pawns & (chess.BB_FILES[0] | chess.BB_FILES[1] | chess.BB_FILES[2]) and b.pawns & (chess.BB_FILES[5] | chess.BB_FILES[6] | chess.BB_FILES[7])))
    f['quiet_moves_50'] = b.halfmove_clock; f['in_check'] = int(b.is_check()); L = list(b.legal_moves); f['legal'] = len(L); f['captures'] = sum(b.is_capture(x) for x in L); f['checks_now'] = sum(b.gives_check(x) for x in L)
    f['queenless_middlegame'] = int(not b.queens and f['npm'] >= 26); f['rook_ending'] = int(not (b.queens | b.knights | b.bishops)); f['castling'] = pop(b.castling_rights)
    return f
if __name__ == '__main__':
    import sys, json
    from multiprocessing import Pool
    F = [l.rstrip('\n').split('\t') for l in open('pos.tsv')]
    with Pool(int(sys.argv[1])) as pool: R_ = pool.map(feats, [r[9] for r in F], 50)
    import csv
    with open('feats.csv', 'w') as h:
        w = csv.writer(h); K_ = list(R_[0]); w.writerow(['id'] + K_)
        for r, x in zip(F, R_): w.writerow([r[0]] + [int(x[k]) for k in K_])
