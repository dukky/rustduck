"""split.py < datagen.txt OUTDIR: split one datagen text file by game.
A new game starts when the ply number does not increase. Role by a hash of the game index:
10% H (held out: scoring only), 45% E (extra positions and search roots), 45% B (base training).
Writes B.txt (datagen lines), and per role E/H: X.own (gid | FEN | score | result, all positions, game order)
and X.roots (one random position per game, same fields)."""
import sys, os, random, zlib
out = sys.argv[1]; os.makedirs(out, exist_ok=True)
F = {k: open(f'{out}/{k}', 'w', buffering=1 << 20) for k in ('B.txt', 'E.own', 'E.roots', 'H.own', 'H.roots')}
gid = -1; last = 10**9; game = []; n = {'B': 0, 'E': 0, 'H': 0}; rng = random.Random(22)
def flush():
    if not game: return
    h = zlib.crc32(b'pos-pilot %d' % gid) % 20
    r = 'H' if h < 2 else 'E' if h < 11 else 'B'
    n[r] += 1
    if r == 'B': F['B.txt'].writelines(game); return
    F[r + '.own'].writelines(f'{gid} | {l}' for l in game)
    F[r + '.roots'].write(f'{gid} | {rng.choice(game)}')
for l in sys.stdin:
    p = l.split(' ', 6); ply = 2 * int(p[5]) + (p[1] == 'b')
    if ply <= last: flush(); game = []; gid += 1
    last = ply; game.append(l)
flush(); print('games', gid + 1, n)
