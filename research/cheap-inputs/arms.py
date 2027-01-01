"""arms.py SEEDS H EPOCHS EPOCHM ARM...: trains each arm for each seed (one after the other, 4 threads), then the losses on both held-out sets; results.tsv gets
a line a net (arm, seed, H, epochs x millions, loss on H, loss on V). What is there is not done again."""
import os, re, subprocess, sys, time
T = os.path.expanduser(os.environ.get('TR', '~/cheap/target-tr/release/nnue-trainer')); D = 'data'
seeds, h, ep, em, arms = [int(x) for x in sys.argv[1].split(',')], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), sys.argv[5:]
low = str(max(16, h // 2 // 4 // 32 * 32 if h > 128 else 16))
R = ['--rel', 'full', '--rel-width', str(h // 2), '--rel-clip', '127']
def M(s): return R + ['--hot', s, '--hot-into', 'm']
def L(s): return M(s) + ['--hot-cols', low]
def S(s): return R + ['--hot', s, '--hot-into', 's']
don, pl = ['--hot-donor', 'data/donor.bin'], ['--hot-plant', '0.06']
P4 = ['--pawn-pairs', 'near', '--pair-cols', str(h // 16)]  # a quarter of the columns that relations leave
ALL = 'files,king,mob,loose,ctrl'
A = {'pst': [], 'base': R, 'pairs': R + ['--pawn-pairs', 'near'], 'xray': R + ['--xray'], 'files-M': M('files'), 'files-L': L('files'), 'files-S': S('files'), 'king-M': M('king'), 'king-L': L('king'),
     'mob-L': L('mob'), 'loose-L': L('loose'), 'ctrl-L': L('ctrl'), 'bundle-L': L(ALL), 'all-S': S('files,king,mob,loose'), 'bundle-M': M(ALL),
     'heads16': R, 'wings-H': R + ['--heads', 'wings'], 'rams-H': R + ['--heads', 'rams'], 'pairs+files-M': R + ['--pawn-pairs', 'near', '--hot', 'files'],
     'pairs4': R + P4, 'pairs4+files-R': R + P4 + ['--hot', 'files', '--hot-side', 'right'], 'pairs4+bundle-R': R + P4 + ['--hot', ALL, '--hot-side', 'right'], 'files-R': M('files') + ['--hot-side', 'right'], 'pairs4+files-M': R + P4 + ['--hot', 'files'], 'pairs4+files-Q': R + P4 + ['--hot', 'files', '--hot-side', 'pairs'], 'shuf-pairs4+files-Q': R + P4 + ['--hot', 'files', '--hot-side', 'pairs'] + don, 'shuf-pairs4+files-R': R + P4 + ['--hot', 'files', '--hot-side', 'right'] + don, 'shuf-pairs4+files-M': R + P4 + ['--hot', 'files'] + don, 'plant-base': R + pl, 'plant-files-M': M('files') + pl, 'plant-files-L': L('files') + pl, 'plant-shuf': M('files') + pl + don}
for k in list(A):
    if '-' in k and k[-1] in 'MLS' and 'plant' not in k and '+' not in k: A['shuf-' + k] = A[k] + don
# Beside narrow pawn pairs and file facts on the free columns (F): more sets there (+) or on the relations' columns (<); their shuffled twins leave pairs and file facts alone.
F = R + P4 + ['--hot-side', 'right']
for n, x in (('king', 'king'), ('mob', 'mob'), ('loose', 'loose'), ('three', 'king,mob,loose'), ('moblo', 'mob,loose'), ('kingmob', 'king,mob'), ('kinglo', 'king,loose')):
    A['F+' + n], A['F<' + n] = F + ['--hot', 'files,' + x], F + ['--hot', 'files,' + x, '--hot-left', x]
    for w in (4, 8, 16, 32): A[f'F+{n}/{w}'] = A['F+' + n] + ['--piece-cols', str(w)]  # on w columns of each half behind the pairs', not all
    for c in '+<': A[f'shuf-F{c}{n}'] = A[f'F{c}{n}'] + don + ['--hot-donor-sets', x]
done = {tuple(l.split('\t')[:4]) for l in open('results.tsv')} if os.path.exists('results.tsv') else set()
for s in seeds:
    for a in arms:
        size = f'{ep}x{em}'
        if (a, str(s), str(h), size) in done: continue
        b = '16' if a in ('heads16', 'wings-H', 'rams-H') else '8'
        net = f'nets/{a.replace("/", "_")}-s{s}-h{h}-{size}.bin'; t0 = time.time()
        cmd = [T, 'train', '--data', D + '/train', '--out', net, '--hidden', str(h), '--buckets', b, '--king-buckets', 'kb8m', '--factorise', '--head', 'pairwise-skip', '--mirror', '--epochs', str(ep), '--epoch-size', str(em * 1000000),
               '--lr', '1e-3', '--lr-end', '1e-5', '--lambda', '0.5', '--wdl-skip', '4', '--seed', str(s), '--threads', '4', '--shuffle-buffer', '8388608', '--ft-clip', '0.498039'] + A[a]
        with open(net + '.log', 'w') as f: r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT)
        log = open(net + '.log').read()
        if r.returncode: print('FAILED', a, s, log[-500:], flush=True); continue
        last = net[:-4] + f'.e{ep}.bin'; out = []
        for v in ('H.bin', 'val-g13.bin'):
            o = subprocess.run([T, 'eval', '--net', last, '--val', f'{D}/{v}', '--buckets', b, '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--best-scale', '--threads', '4'] + A[a], capture_output=True, text=True)
            m = re.search(r'best scale x[0-9.]+: loss ([0-9.]+)', o.stdout)
            out.append(m.group(1) if m else 'ERR ' + (o.stdout + o.stderr)[-300:].replace('\n', ' '))
        with open('results.tsv', 'a') as f: f.write('\t'.join([a, str(s), str(h), size] + out + [str(int(time.time() - t0))]) + '\n')
        print(a, s, *out, int(time.time() - t0), 's', flush=True)
