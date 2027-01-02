"""lasso.py TURNOVER FREQ MILLIONS LAMBDA...: the choice as first planned: from the control (rows at zero) on, every row without classes pays lambda x its changes an evaluation for each
step of training (group lasso); pieces, relations and the rest pay nothing, so they keep what they can carry and a pair's row lives only by what they cannot. Reports the rows left,
their changes an evaluation (twins both counted if one lives) and the loss on H8; writes lists/lasso-LAMBDA-M.ids. Two references with the same start and steps: LAMBDA `none`, no pairs at all; `0`, all pairs free, with hold-back 100,000. LAMBDA `free:L-M`: the pairs of lists/lasso-L-M.ids alone, free of charge, so that no shortening hides what they can do. FREQ: `--ap-score` sums (occurrences)."""
import array, os, re, struct, subprocess, sys
T, M = './nnue-trainer4', 768; pid = lambda a, b: a * (2 * M - 1 - a) // 2 + b - a - 1
pair = [(a, b) for a in range(M) for b in range(a + 1, M)]; tw = lambda m: (m + 384) % 768 ^ 56; P = len(pair)
def twin(q): a, b = map(tw, pair[q]); return pid(a, b) if a < b else pid(b, a)
t = open(sys.argv[1], 'rb').read(); ev, _ = struct.unpack('<QQ', t[:16]); t = array.array('I', t[16:]); v = array.array('d', open(sys.argv[2], 'rb').read()); pos = v[-1]
kind = [pair[q][0] // 64 * 12 + pair[q][1] // 64 for q in range(P)]; ch, ac = [0] * 144, [0] * 144
for q in range(P): ch[kind[q]] += t[2 * q]; ac[kind[q]] += t[2 * q + 1]
c = [(t[2 * q] + 50 * ch[kind[q]] / max(1, ac[kind[q]])) / (t[2 * q + 1] + 50) * (t[2 * q + 1] + 1e6 * v[9 * q] / pos) / (ev + 1e6) for q in range(P)]
if not os.path.exists('price.bin'):   # twins pay alike; a floor of one change in 100,000 evaluations
    o = array.array('f', [0.0]) * (3 * P)
    for q in range(P): x = twin(q); o[3 * q] = max((c[q] + c[x]) / 2, 1e-5)
    open('price.bin', 'wb').write(o.tobytes())
S = ['--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', '4', '--rel', 'full', '--rel-width', '128', '--rel-clip', '127', '--pawn-pairs', 'near', '--pair-cols', '16', '--hot', 'files', '--hot-side', 'right', '--ap', '32', '--ap-flat']
for lam in sys.argv[4:]:
    only = f'lists/lasso-{lam[5:]}.ids' if lam.startswith('free:') else None
    n = f"nets/lasso-{lam.replace(':', '-')}-{sys.argv[3]}"; Q = S[:-3] if lam == 'none' else S + (['--ap-list', only] if only else []); A = [] if lam == 'none' else ['--ap-ridge', '100000'] if lam == '0' or only else ['--ap-price', 'price.bin', '--ap-lambda', lam]
    r = subprocess.run([T, 'train', '--data', 'data/train8', '--stream-stride', '8', '--out', n + '.bin', '--hidden', '256', '--factorise', '--mirror', '--epochs', '1', '--epoch-size', str(int(sys.argv[3]) * 1000000), '--lr', '1e-3', '--lr-end', '1e-5',
        '--wdl-skip', '4', '--seed', '12', '--shuffle-buffer', '8388608', '--ft-clip', '0.498039', '--checkpoint', '/dev/null', '--init', 'nets/base+s8-s2-h256-100.e1.bin', *Q, *A], capture_output=True, text=True)
    open(n + '.log', 'w').write(r.stdout + r.stderr)
    if r.returncode: print('FAILED', lam, r.stderr[-300:]); sys.exit(1)
    ev8 = lambda: re.search('best scale x[0-9.]+: loss ([0-9.]+)', subprocess.run([T, 'eval', '--net', n + '.e1.bin', '--val', 'data/H8.bin', *Q, '--best-scale'], capture_output=True, text=True).stdout)[1]
    if lam == 'none': print(f'no pairs, {sys.argv[3]} million: H8 {ev8()}', flush=True); continue
    if only: print(f'{lam}, {sys.argv[3]} million: H8 {ev8()}', flush=True); continue
    w = open(n + '.e1.bin.ap', 'rb').read(); live = {q for q in range(P) if any(w[3 * q * 64:3 * q * 64 + 64])}; live |= {twin(q) for q in live}
    ids = array.array('I', sorted(3 * q for q in live)); open(f'lists/lasso-{lam}-{sys.argv[3]}.ids', 'wb').write(ids.tobytes())
    print(f"lambda {lam}, {sys.argv[3]} million: {len(ids)} rows, {sum(c[q] for q in live):.2f} changes an evaluation, {sum(v[9 * q] for q in live) / pos / 2:.1f} active a side, H8 {ev8()}", flush=True)
