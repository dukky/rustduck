"""arms.py SEEDS MILLIONS ARM...: as research/factored-pairs/arms.py (same data, recipe, seed, 256 columns): trains each arm for each seed on data/train3, one position in
three, then the losses at the best scale on H, H3 (H without the positions that are in the training data) and V, and by men on H3. A line a net in results.tsv:
arm, seed, millions, training loss, H, H3, V, H3 by men (3-12, 13-24, 25-32), seconds. What is there is not done again. T = threads.
Arms, [x = 1, 3, 10: rate of the new part, default 1]: base; d0 (16 more plain lanes a side, no read); d1, d2, d4 (reads; d4 uses the two matrices twice); q2, q1 (two reads, one read from
a learned constant; q1 folds into plain rows); n2 (fixed network on the same sums); w2 (two reads, width 32); without a table, through the net's own relation sums (`shared.rs`): s2, f2, p2 as d2, q2, n2;
s1, s4: one and four reads; t2, t4: two and four queries a side; l1, l2: s1, s2 in the lean form. d2x3, d2x3z4 etc. (z = range of the clip). `old:base`, `old:flat`: judges old/ARM.e1.bin, trains nothing.
PLANT=chain:0.5 etc.: target = the plant alone (`links.rs`), judged on V only, results: loss, the share of the plant's variance that the net misses, and of pairs of boards
that agree in men, attacks, defences and attacked men, the share that the net puts in the right order (50 = knows nothing); then V by men, seconds.
All in runs/REV-DATA/ : REV = first word of the file REV (the trainer's commit), DATA = plants, or the variable DATA (train3)."""
import os, re, subprocess, sys, time
T, L = './nnue-trainer', 'data'; N = os.environ.get('T', '4'); PLANT = os.environ.get('PLANT')
VAL = [(v, L + '/' + f) for v, f in (('H', 'H.bin'), ('H3', 'H3.bin'), ('V', 'val-g13.bin'), ('H8', 'H8.bin')) if os.path.exists(L + '/' + f)]  # H8: H without the positions in train8
R = ['--rel', 'full', '--rel-width', '128', '--rel-clip', '127', '--pawn-pairs', 'near', '--pair-cols', '16', '--hot', 'files', '--hot-side', 'right']
A = {'base': [], 'd0': ['--dyn', '0'], 'd1': ['--dyn', '1'], 'd2': ['--dyn', '2'], 'd4': ['--dyn', '4'], 'q1': ['--dyn', '1', '--dyn-query', 'fixed'], 'q2': ['--dyn', '2', '--dyn-query', 'fixed'], 'n2': ['--dyn', '2', '--dyn-fixed'],
     's1': ['--shared', '1'], 's2': ['--shared', '2'], 's4': ['--shared', '4'], 'f2': ['--shared', '2', '--shared-query', 'fixed'], 'l2': ['--shared', '2', '--shared-lean'], 'l1': ['--shared', '1', '--shared-lean'],
     'f1': ['--shared', '1', '--shared-query', 'fixed'], 'p2': ['--shared', '2', '--shared-plain'],
     't2': ['--shared', '2', '--shared-queries', '2'], 't4': ['--shared', '2', '--shared-queries', '4'],  # only with +h512: the net's own relation columns as the matrix
     'w2': ['--dyn', '2', '--dyn-width', '32'], 'flat': ['--ap', '32', '--ap-shared', '--ap-flat']}
S = ['--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', N] + (['--plant', PLANT, '--plant-only'] if PLANT else [])
PLAIN = ['--fac', '1', '--fac-plain', '--fac-rate', '3']  # +plain: faster learning of plain piece facts (lin1r3 of the factored pairs)
def args(a):
    if a == 'old:plain': return PLAIN
    a = a.removesuffix('+h512')  # 512 columns, half of them fed by relations, 32 of each half by pawn pairs
    # +s8: the larger data train8, one position in eight.
    w = '--shared' if a[0] in 'sfptl' else '--dyn'
    k, x, z = re.fullmatch(r'(\w\d?|base|flat)(?:x([0-9.]+))?(?:z([0-9.]+))?', a.split(':')[-1].removesuffix('+s8').removesuffix('+plain')).groups(); return A[k] + PLAIN * ('+plain' in a) + ([w + '-rate', x] if x else []) + ([w + '-range', z] if z else [])
OUT = f"runs/{open('REV').read().split()[0]}-{'plants' if PLANT else os.environ.get('DATA', 'train3')}"; TSV = OUT + '/results.tsv'; P = PLANT.replace(':', '-') + '-' if PLANT else ''
seeds, em, arms = [int(x) for x in sys.argv[1].split(',')], int(sys.argv[2]), sys.argv[3:]
done = {tuple(l.split('\t')[:3]) for l in open(TSV)} if os.path.exists(TSV) else set()
for d in ('nets', 'blocks'): os.makedirs(f'{OUT}/{d}', exist_ok=True)
bad = 0
for s in seeds:
    for a in arms:
        if (P + a, str(s), str(em)) in done: continue
        more = args(a); W = 512 if '+h512' in a else 256; R[3], R[9] = str(W // 2), str(W // 16); name = f"{P}{a.replace(':', '-')}-s{s}-{em}"; net = f'{OUT}/nets/{name}.bin'; last = f'{OUT}/nets/{name}.e1.bin'; t0 = time.time(); loss = '-'
        if a.startswith('old:'): last = f'old/{a[4:]}.e1.bin'
        else:
            cmd = [T, 'train', '--data', L + ('/train' if PLANT else '/train8' if '+s8' in a else '/train3'), '--stream-stride', '8' if '+s8' in a else '3', '--out', net, '--hidden', str(W), '--factorise', '--mirror', '--epochs', '1', '--epoch-size', str(em * 1000000),
                   '--lr', '1e-3', '--lr-end', '1e-5', '--wdl-skip', '4', '--seed', str(s), '--shuffle-buffer', '1000000' if PLANT else '8388608', '--ft-clip', '0.498039', '--checkpoint', '/dev/null'] + S + R + more
            with open(net + '.log', 'w') as f: r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT)
            t = open(net + '.log').read(); m = re.search(r'^epoch 1 .* train ([0-9.]+)', t, re.M)
            if r.returncode or not m: print('FAILED', a, s, t[-500:], flush=True); bad = 1; continue
            loss = m.group(1)
            for x in (net, net + '.rel'):  # the same as `last`
                if os.path.exists(x): os.remove(x)
        out, men = [], []
        for v, f in ((('V', L + '/V.bin'),) if PLANT else VAL):
            o = subprocess.run([T, 'eval', '--net', last, '--val', f, '--best-scale', '--blocks', f'{OUT}/blocks/{name}.{v}'] + S + R + more, capture_output=True, text=True)
            m = re.search(r'best scale x[0-9.]+: loss ([0-9.]+)', o.stdout); b = re.findall(r'\d+-\d+: \d+ ([0-9.]+)', o.stdout)
            if o.returncode or not m or len(b) != 3: break
            out.append(m.group(1))
            if v in ('H3', 'V')[:1 + bool(PLANT)]: men = b
        if len(out) != (1 if PLANT else len(VAL)): print('FAILED eval', a, s, (o.stdout + o.stderr)[-500:], flush=True); bad = 1; continue
        if PLANT:
            out.append(f"{100 * float(out[0]) / float(re.search(r'plant variance ([0-9.]+)', o.stdout).group(1)):.2f}")
            out.append(re.search(r'right order ([0-9.]+)', o.stdout).group(1))
            for x in (last, last + '.rel', last + '.dyn'):  # 60 MB a net
                if os.path.exists(x): os.remove(x)
        with open(TSV, 'a') as f: f.write('\t'.join([P + a, str(s), str(em), loss] + out[:3] + men + out[3:] + [str(int(time.time() - t0))]) + '\n')
        print(P + a, s, loss, *out, *men, int(time.time() - t0), 's', flush=True)
sys.exit(bad)
