"""bands.py, on the server: the held-out set H without positions that occur in the less related training data (H3, made by `holdout`), in bands by how far into
its game's record a position stands. The records hold no ply: a new game starts where the number of men goes up in the unpacked held.rfp, and positions are counted from there
(some records skip plies, so this is at least the ply since the record began). Also the positions that were removed (dup), and bands by men."""
import os, subprocess
T = './nnue-trainer2'; subprocess.run([T, 'unpack', 'data/held.rfp', 'data/held.bin'], check=True, capture_output=True)
R = lambda p: (lambda b: [b[i:i + 32] for i in range(0, len(b), 32)])(open(p, 'rb').read())
h3 = set(R('data/H3.bin')); h = R('data/H.bin'); out = {k: [] for k in ('ply0-19', 'ply20-59', 'ply60', 'men25-32', 'men13-24', 'men3-12')}
last = 99; at = 0; games = 0
for r in R('data/held.bin'):
    n = int.from_bytes(r[:8], 'little').bit_count()
    if n > last or last == 99: at = 0; games += 1
    last = n
    if r in h3: out['ply0-19' if at < 20 else 'ply20-59' if at < 60 else 'ply60'].append(r); out['men25-32' if n > 24 else 'men13-24' if n > 12 else 'men3-12'].append(r)
    at += 1
out['dup'] = [r for r in h if r not in h3]; os.unlink('data/held.bin')
print(games, 'games,', len(h), 'in H,', len(h3), 'different ones in H3')
S = ['--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', '2', '--rel', 'full', '--rel-width', '128', '--rel-clip', '127', '--pawn-pairs', 'near', '--pair-cols', '16', '--hot', 'files', '--hot-side', 'right']
for k, v in out.items():
    open('data/band.bin', 'wb').write(b''.join(v)); l = []
    for a, more in (('base+s3', []), ('base+ap32+sh+s3', ['--ap', '32', '--ap-shared'])):
        o = subprocess.run([T, 'eval', '--net', f'nets/{a}-s1-h256-100.e1.bin', '--val', 'data/band.bin', *S, *more], capture_output=True, text=True).stdout
        l.append(float(o.split(' loss ')[1].split()[0]))
    print(f'{k:9} {len(v):8} positions  {l[0]:.6f} {l[1]:.6f}  gain {100 * (l[0] - l[1]) / l[0]:+.2f}%', flush=True)
os.unlink('data/band.bin')
