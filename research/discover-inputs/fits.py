"""fits.py MODE NET SAMPLES(M) ARM...: predicted gain of new rows, from the base net alone. MODE new (B: only the new rows train), all (B2: everything trains).
NET small|wide. Loss blocks on H and V to blocks/, a line a fit to fits.tsv. What is there is not done again."""
import os, subprocess, sys, time, re
T = os.path.expanduser(os.environ.get('DT', '~/disc/target/release/nnue-trainer')); os.chdir(os.path.expanduser('~/disc'))
mode, size, m, arms = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
wide = size == 'wide'; H = 1024 if wide else 128
low = 128 if wide else 16; quarter = 128 if wide else 8
R = ['--rel', 'full', '--rel-width', str(H // 2), '--rel-clip', '127']
def hot(s, *x): return R + ['--hot', s] + list(x)
ALL = 'files,king,mob,loose,ctrl'; L = ['--hot-cols', str(low)]; P4 = ['--pawn-pairs', 'near', '--pair-cols', str(quarter)]
FP = lambda f: ['--found', f'found/{f}.ids']
# arm: (base net, flags of the arm); what it is compared with is the base itself
A = {'rel': ('pst', R), 'xray': ('base', R + ['--xray']), 'pairs': ('base', R + ['--pawn-pairs', 'near']), 'pairs4': ('base', R + P4),
     'files-M': ('base', hot('files')), 'files-L': ('base', hot('files', *L)), 'files-S': ('base', hot('files', '--hot-into', 's')), 'king-L': ('base', hot('king', *L)),
     'mob-L': ('base', hot('mob', *L)), 'loose-L': ('base', hot('loose', *L)), 'ctrl-L': ('base', hot('ctrl', *L)), 'bundle-L': ('base', hot(ALL, *L)),
     'all-S': ('base', hot('files,king,mob,loose', '--hot-into', 's')), 'pairs+files-M': ('base', hot('files', '--pawn-pairs', 'near')),
     'pairs4+files-R': ('base', R + P4 + ['--hot', 'files', '--hot-side', 'right']), 'heads16': ('h16count', R), 'wings-H': ('h16twice', R + ['--heads', 'wings']), 'rams-H': ('h16twice', R + ['--heads', 'rams']),
     'pst+pairs': ('pst', R + ['--rel-mute', '--pawn-pairs', 'near']), 'ctrl-M': ('base', hot('ctrl')), 'king-M': ('base', hot('king')), 'loose-M': ('base', hot('loose')), 'mob-M': ('base', hot('mob'))}
for k in list(A):
    if '--hot' in A[k][1]: A['shuf-' + k] = (A[k][0], A[k][1] + ['--hot-donor', 'data/donor.bin'])
if wide: A = {k: ('wide-ctl' if b == 'base' else b, f) for k, (b, f) in A.items()}
for k, of in [('rel', 'rel'), ('xray', 'xray'), ('pairs', 'pairs')] + [(k, 'hot') for k in A if '--hot' in A[k][1]]:  # the same facts from a position with the same material and kings
    if not k.startswith('shuf-'): A['twin-' + k] = (A[k][0], A[k][1] + ['--twin', 'data/twins.bin', '--twin-for', of])
for a in arms:  # found:BASE:FILE[:right|:mute]
    if a.startswith('found:'):
        _, b, f, *x = a.split(':'); fl = list(R)
        if 'pairs' in b: fl += ['--pawn-pairs', 'near']
        if 'right' in x: fl += ['--hot-side', 'right']
        if 'mute' in x: fl += ['--rel-mute']
        if 'twin' in x: fl += ['--twin', 'data/twins.bin', '--twin-for', 'hot']
        A[a] = (b, fl + FP(f))
env = os.environ.get('PLANT', ''); plant = ['--plant-at', env] if env else []; tag = '-plant' + env if env else ''
done = {tuple(l.split('\t')[:5]) for l in open('fits.tsv')} if os.path.exists('fits.tsv') else set()
def judge(net, flags, b, name):
    out = []
    for v in ('H.bin', 'val-g13.bin'):
        r = subprocess.run([T, 'eval', '--net', net, '--val', 'data/' + v, '--buckets', b, '--king-buckets', 'kb64-a' if wide else 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--best-scale', '--threads', '4',
                            '--blocks', f'blocks/{name}.{v[0]}'] + flags + plant, capture_output=True, text=True)
        g = re.search(r'best scale x[0-9.]+: loss ([0-9.]+)', r.stdout); out.append(g.group(1) if g else 'ERR ' + r.stderr[-300:].replace('\n', ' '))
    return out
def go(name, base, flags, only, b):
    key = (name + tag, mode, size, m, '1')
    if key in done: return
    net = f'fit/{name.replace(":", "_")}{tag}-{mode}-{size}-{m}'; t0 = time.time()
    lr = '1e-3' if mode == 'new' else '5e-4'
    if wide: lr = '5e-4' if mode == 'new' else '2e-4'
    cmd = [T, 'train', '--data', 'data/train', '--init', f'nets/{base}.bin', '--out', net + '.bin', '--checkpoint', '/dev/null', '--hidden', str(H), '--buckets', b, '--king-buckets', 'kb64-a' if wide else 'kb8m', '--head', 'pairwise-skip',
           '--mirror', '--epochs', '1', '--epoch-size', m + '000000', '--lr', lr, '--lr-end', '1e-5', '--lambda', '0.5', '--wdl-skip', '4', '--seed', '5', '--threads', '4', '--shuffle-buffer', '8388608'] + ([] if wide else ['--ft-clip', '0.498039']) + only + flags + plant
    with open(net + '.log', 'w') as f: r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT)
    if r.returncode: print('FAILED', name, open(net + '.log').read()[-400:], flush=True); return
    res = judge(net + '.bin', flags, b, f'{os.path.basename(net)}')
    for x in ('.e1.bin', '.e1.bin.rel', '.e1.bin.thr', '.progress') + (('.bin.rel', '.bin', '.bin.thr') if 'keep' not in os.environ else ()):
        if os.path.exists(net + x): os.unlink(net + x)
    with open('fits.tsv', 'a') as f: f.write('\t'.join([*key, base, *res, str(int(time.time() - t0))]) + '\n')
    print(name, *res, int(time.time() - t0), 's', flush=True)
for a in ['fit', 'blocks']: os.makedirs(a, exist_ok=True)
bases = {A[a][0] for a in arms}
for b in sorted(bases):
    n16 = '16' if b.startswith('h16') else '8'; fl = R + (['--heads', 'wings'] if b == 'h16twice' else []) if b != 'pst' else []
    if 'pairs' in b: fl = fl + ['--pawn-pairs', 'near']
    if mode == 'all': go('base:' + b, b, fl, [], n16)
    elif b.startswith('h16'): go('base:head8', 'base', R, ['--only', 'head'], '8')
    if not os.path.exists(f'blocks/base-{b}{tag}.H'):
        r = judge(f'nets/{b}.bin', fl, n16, f'base-{b}{tag}')
        with open('fits.tsv', 'a') as f: f.write('\t'.join([f'start:{b}{tag}', '-', size, '0', '1', b, *r, '0']) + '\n')
for a in arms:
    b, fl = A[a]; n16 = '16' if b.startswith('h16') else '8'
    go(a, b, fl, [] if mode == 'all' else ['--only', 'head'] if b.startswith('h16') else ['--only', 'new'], n16)
