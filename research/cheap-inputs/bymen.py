"""bymen.py BASE,SEED,WIDTH ARM,SEED,WIDTH ...: gain of finished nets over the first one by number of men, on the whole held-out set H split into files by men. One thread, beside training."""
import os, re, subprocess, sys
want, sys.argv = sys.argv[1:], ['arms.py', '0', '128', '1', '100']
src = open('arms.py').read(); src = src[:src.index('done = {tuple(')]
BINS = [(2, 7), (8, 12), (13, 16), (17, 20), (21, 24), (25, 28), (29, 32)]; n = {}
b = open('data/H.bin', 'rb').read(); parts = [bytearray() for _ in BINS]
for i in range(0, len(b), 32):
    m = int.from_bytes(b[i:i + 8], 'little').bit_count(); parts[next(k for k, x in enumerate(BINS) if m <= x[1])] += b[i:i + 32]
for k, p in enumerate(parts): n[k] = len(p) // 32; open(f'data/H-men{k}.bin', 'wb').write(p)
T, loss = os.path.expanduser('~/cheap/target-f/release/nnue-trainer'), {}
for w in want:
    a, s, h = w.split(','); sys.argv[2] = h; env = {}; exec(src, env)
    for k in range(len(BINS)):
        o = subprocess.run([T, 'eval', '--net', f'nets/{a}-s{s}-h{h}-1x100.e1.bin', '--val', f'data/H-men{k}.bin', '--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', '1'] + env['A'][a], capture_output=True, text=True).stdout
        loss[w, k] = float(re.search(r'loss ([0-9.]+)', o).group(1))
    print(w, *[f'{loss[w, k]:.6f}' for k in range(len(BINS))], flush=True)
tot = sum(n.values()); print('men        ' + ' '.join(f'{a}-{z}'.rjust(7) for a, z in BINS)); print('positions  ' + ' '.join(f'{100 * n[k] / tot:6.1f}%' for k in n))
for w in want[1:]:
    d = [loss[want[0], k] - loss[w, k] for k in n]; all_ = sum(d[k] * n[k] for k in n)
    print(f'{w}\n  gain       ' + ' '.join(f'{100 * d[k] / loss[want[0], k]:6.2f}%' for k in n) + '\n  share of it' + ' '.join(f'{100 * d[k] * n[k] / all_:6.1f}%' for k in n), flush=True)
