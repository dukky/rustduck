"""Exact two-ply pooling check. Run at repo root with the project reader on PYTHONPATH.
git show 46d8ce8e:research/bet-second-opinion-1231/chesslib.py > /tmp/chesslib.py
PYTHONPATH=/tmp python3 scripts/diag/reply_pool.py
"""
from collections import Counter
from pathlib import Path
from random import Random

from chesslib import Board

START = 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1'


def boards():
    for line in Path('scripts/openings.txt').read_text().splitlines():
        if not line.strip() or line.startswith('#'):
            continue
        pos, _, moves = line.partition(' moves ')
        board = Board(START if pos == 'startpos' else pos.removeprefix('fen '))
        for move in moves.split():
            board.make(board.from_uci(move))
        yield 'openings', board
    for line in Path('scripts/diag/clover-misses.epd').read_text().splitlines():
        if line and not line.startswith('#'):
            yield 'selected', Board(line.split(' am ')[0])


def key(b, move):
    s, t, promo = move
    p = b.b[s]
    captured = b.b[t]
    if p.upper() == 'P' and s % 8 != t % 8 and not captured:
        captured = 'ep'
    return p, s, t, promo, captured


def check(b, counts, rng):
    # Each bit is a separate learned question, here replaced by random test bits.
    tags = {}

    def tag(k, veto=False):
        if k not in tags:
            bits = rng.getrandbits(64)
            for _ in range(3 if veto else 1):
                bits &= rng.getrandbits(64)
            tags[k] = bits
        return tags[k]

    groups = {}
    direct = 0
    for move in b.legal():
        offer = tag(key(b, move))
        undo = b.make(move)
        replies = frozenset(key(b, r) for r in b.legal())
        if not replies:
            # Terminals use their own tokens, not a vacuous success.
            replies = frozenset([('mate' if b.in_check() else 'stalemate',)])
        b.unmake(undo)
        groups[replies] = groups.get(replies, 0) | offer
        left = offer
        for reply in sorted(replies, key=repr):
            left &= ~tag(reply, True)
        direct |= left
        counts['moves'] += 1
        counts['edges'] += len(replies)

    assert direct == pooled(groups, lambda item: tag(item, True), counts)
    counts['true_bits'] += direct.bit_count()
    counts['boards'] += 1
    counts['sets'] += len(groups)
    counts['unique'] += len(set().union(*groups))


def pooled(groups, veto, counts):
    def solve(rows, removed=frozenset()):
        # Pull common vetoes outside the OR. Split on the most even remaining veto.
        common = frozenset.intersection(*rows)
        blocked = 0
        for item in common:
            blocked |= veto(item)
        counts['veto_reads'] += len(common)
        if len(rows) == 1:
            return groups[rows[0] | removed] & ~blocked
        sizes = Counter(k for row in rows for k in row - common)
        split = min(sizes, key=lambda k: (abs(2 * sizes[k] - len(rows)), repr(k)))
        removed |= common
        both = solve([r - common for r in rows if split in r], removed) | solve(
            [r - common for r in rows if split not in r], removed)
        return both & ~blocked

    return solve(list(groups)) if groups else 0


if __name__ == '__main__':
    safe, danger = frozenset([0]), frozenset([1])
    assert pooled({safe: 1, danger: 0}, int, Counter()) == 1
    assert pooled({danger: 1, safe: 0}, int, Counter()) == 0
    rng = Random(101)
    totals = {'openings': Counter(), 'selected': Counter()}
    for section, board in boards():
        check(board, totals[section], rng)
    for section, counts in totals.items():
        print(section, dict(counts))
