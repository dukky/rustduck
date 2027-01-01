"""found.py: were the twelve planted steps found? On H8 (H without positions of the training data), nets of seed 2.
1. The measure fixed on 1 January 14:20: what the planted facts are worth = loss on the planted target of a net that never saw them, less the same with the plant added to its output;
   what a net trained with them won back = the loss of its twin without plants there, less its own.
2. Added when the worth turned out small (so after a look at the nets' losses): per position, output of the net trained with plants less that of the one trained without, regressed on the plant. 1 = learnt in full."""
import array, subprocess
T = './nnue-trainer3'; P = ['--ap-plant', open('plants.txt').read().strip()]
S = ['--val', 'data/H8.bin', '--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', '4', '--rel', 'full', '--rel-width', '128', '--rel-clip', '127', '--pawn-pairs', 'near', '--pair-cols', '16', '--hot', 'files', '--hot-side', 'right']
A = ['--ap', '32', '--ap-shared']
def run(a, *more): return subprocess.run([T, 'eval', '--net', f'nets/{a}-s2-h256-100.e1.bin', *S, *P, *(A if 'ap32' in a else []), *more], capture_output=True, text=True, check=True).stdout
loss = lambda a, *m: float(run(a, '--best-scale', *m).split('best scale')[1].split('loss ')[1].split()[0])
def dump(a): run(a, '--dump', 'd.bin'); v = array.array('f', open('d.bin', 'rb').read()); return v[::2], v[1::2]
for a, b in (('base+s8', 'base+plant+s8'), ('base+ap32+sh+k5+s8', 'base+ap32+sh+k5+plant+s8')):
    without, oracle, trained = loss(a), loss(a, '--oracle'), loss(b); w = without - oracle
    (x, p), (y, _) = dump(a), dump(b); n = len(p); d = [v - u for u, v in zip(x, y)]; md, mp = sum(d) / n, sum(p) / n
    vp = sum((q - mp) ** 2 for q in p); s = sum((e - md) * (q - mp) for e, q in zip(d, p)) / vp; res = sum((e - md - s * (q - mp)) ** 2 for e, q in zip(d, p)) / n
    print(f'{a}: worth {100 * w / without:.3f}% of the loss ({without:.6f} -> {oracle:.6f}), won back {100 * (without - trained) / without:+.3f}% ({(without - trained) / w:.0%}); slope {s:.3f} +- {1.96 * (res * 4 / vp) ** .5:.3f} (error allows for fours of related positions); planted in {sum(q != 0 for q in p) / n:.1%}', flush=True)
import os; os.unlink('d.bin')
