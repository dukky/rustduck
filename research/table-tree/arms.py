"""arms.py SEEDS MILLIONS ARM...: as research/dynamic-layers/arms.py (same data, recipe, seed, 256 columns): trains each arm on data/train3, one position in three, then the
losses at the best scale on H, H3 (H without the positions that are in the training data) and V, and by men on H3. A line a net in runs/REV-DATA/results.tsv: arm, seed, millions,
training loss, H, H3, V, H3 by men (3-12, 13-24, 25-32), seconds. What is there is not done again. T = threads.
Arms: base, or GEOMETRY WIDTH [l LEVELS] [x RATE] [h|c]: tiles16, tiles64x3, lines12, rand16, twins12 (two random trees, the control of lines12), flat32 (= tiles32l0: a bag of the same codes), lanes64, tiles16l2 (merges up to level
2); h, c: into the head only, into the free columns only. e, b (last): with the attacks that end, or end and start, on a leaf's squares; a: the same with the starts in another leaf (control). A+B: both in one net.
basew: the base with its plain rows on all free columns, not half of them. ARM+h512: 512 columns, everything beside them in proportion.
ARM+s8 (last): data/train8, one position in eight, judged on H8 (H without the positions in train8) in the place of H3. `old:base`, `old:flat`: judges old/ARM.e1.bin, trains nothing (only with PLAIN=0).
PLAIN=1 (default on chess): every arm and the base with `--fac 1 --fac-plain --fac-rate 3`, plain piece facts that learn faster, so that no arm gains by that alone.
PLANT=ray:0.5 etc.: target = the plant alone (`links.rs`), data/train, judged on V only: loss, the share of the plant's variance that the net misses, and of pairs of boards that
agree in the key of `links::pairs` the share put in the right order (50 = knows nothing); then V by men, seconds. REL=0: the net without rows for relations (for `ray`)."""
import os, re, subprocess, sys, time
T, L = './nnue-trainer', 'data'; N = os.environ.get('T', '4'); PLANT = os.environ.get('PLANT')
VAL = (('H', L + '/H.bin'), ('H3', L + '/H3.bin'), ('V', L + '/val-g13.bin'))
KEEP = os.environ.get("KEEP"); R = ['--rel', 'full', '--rel-width', '128', '--rel-clip', '127', '--pawn-pairs', 'near', '--pair-cols', '16', '--hot', 'files', '--hot-side', 'right'] if os.environ.get('REL') != '0' else []
PLAIN = os.environ.get('PLAIN', '0' if PLANT else '1') == '1'; R += ['--fac', '1', '--fac-plain', '--fac-rate', '3'] if PLAIN else []
S = ['--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', N] + (['--plant', PLANT, '--plant-only'] if PLANT else [])
def args(a):
    a = a.removesuffix('+s8').removesuffix('+h512')
    if a in ('base', 'basew', 'old:base'): return []
    if '+' in a:  # two parts in one net
        one, two = a.split('+'); return args(one) + [s.replace('--tree', '--tree2') for s in args(two)]
    if a == 'old:flat': return ['--ap', '32', '--ap-shared', '--ap-flat']
    g, w, l, x, i, e = re.fullmatch(r'(tiles|lines|twins|rand(?:\d_)?|flat|lanes)(\d+)(?:l(\d))?(?:x([0-9.]+))?([hc])?([eba])?', a).groups()
    if g == 'flat': g, l = 'tiles', '0'
    return ['--tree', g.rstrip('_'), '--tree-width', w] + (['--tree-levels', l] if l else []) + (['--tree-rate', x] if x else []) + (['--tree-into', {'h': 'head', 'c': 'cols'}[i]] if i else []) + (['--tree-attacks', {'e': 'end', 'b': 'both', 'a': 'apart'}[e]] if e else [])
OUT = f"runs/{open('REV').read().split()[0]}-{'plants' if PLANT else 'train3'}"; TSV = OUT + '/results.tsv'; P = (PLANT.replace(':', '-') + '-' + ('' if '--rel' in R else 'norel-') + ('plain-' if PLAIN else '')) if PLANT else ''
seeds, em, arms = [int(x) for x in sys.argv[1].split(',')], int(sys.argv[2]), sys.argv[3:]
def width(a):  # switches that grow with the net
    w = 512 if '+h512' in a else 256; r = R[:]
    if '--rel' in r: r[r.index('--rel-width') + 1], r[r.index('--pair-cols') + 1] = str(w // 2), str(w // 16)
    if PLAIN: r += ['--fac-cols', str(w // 8 * (2 if a == 'basew' else 1))]
    return w, r + (['--tree-cols', str(w // 4)] if '--tree' in args(a) and w > 256 else [])
for a in arms: args(a); assert not (PLAIN and a.startswith('old:')), 'the old nets have no plain rows'
done = {tuple(l.split('\t')[:3]) for l in open(TSV)} if os.path.exists(TSV) else set()
for d in ('nets', 'blocks'): os.makedirs(f'{OUT}/{d}', exist_ok=True)
bad = 0
for s in seeds:
    for a in arms:
        if (P + a, str(s), str(em)) in done: continue
        more = args(a); W, RW = width(a); name = f"{P}{a.replace(':', '-')}-s{s}-{em}"; net = f'{OUT}/nets/{name}.bin'; last = f'{OUT}/nets/{name}.e1.bin'; t0 = time.time(); loss = '-'
        if a.startswith('old:'): last = f'old/{a[4:]}.e1.bin'
        else:
            cmd = [T, 'train', '--data', L + ('/train' if PLANT else '/train8' if a.endswith('+s8') else '/train3'), '--stream-stride', '8' if a.endswith('+s8') else '3', '--out', net, '--hidden', str(W), '--factorise', '--mirror', '--epochs', '1', '--epoch-size', str(em * 1000000),
                   '--lr', '1e-3', '--lr-end', '1e-5', '--wdl-skip', '4', '--seed', str(s), '--shuffle-buffer', '1000000' if PLANT else '8388608', '--ft-clip', '0.498039', '--checkpoint', '/dev/null'] + S + RW + more
            with open(net + '.log', 'w') as f: r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT)
            t = open(net + '.log').read(); m = re.search(r'^epoch 1 .* train ([0-9.]+)', t, re.M)
            if r.returncode or not m: print('FAILED', a, s, t[-500:], flush=True); bad = 1; continue
            loss = m.group(1)
            for x in (net, net + '.rel'):  # the same as `last`
                if os.path.exists(x): os.remove(x)
        out, men = [], []
        for v, f in ((('V', L + '/V.bin'),) if PLANT else [(v.replace('H3', 'H8'), f.replace('H3', 'H8')) for v, f in VAL] if a.endswith('+s8') else VAL):
            o = subprocess.run([T, 'eval', '--net', last, '--val', f, '--best-scale', '--blocks', f'{OUT}/blocks/{name}.{v}'] + S + RW + more, capture_output=True, text=True)
            m = re.search(r'best scale x[0-9.]+: loss ([0-9.]+)', o.stdout); b = re.findall(r'\d+-\d+: \d+ ([0-9.]+)', o.stdout)
            if o.returncode or not m or len(b) != 3: break
            out.append(m.group(1))
            if v in ('H3', 'H8') or PLANT: men = b
        if len(out) != (1 if PLANT else 3): print('FAILED eval', a, s, (o.stdout + o.stderr)[-500:], flush=True); bad = 1; continue
        if PLANT:
            out.append(f"{100 * float(out[0]) / float(re.search(r'plant variance ([0-9.]+)', o.stdout).group(1)):.2f}")
            out.append(re.search(r'right order ([0-9.]+)', o.stdout).group(1))
            for x in () if KEEP else (last, last + ".rel", last + ".tree", last + ".tree2", last + ".fac"):  # plants: numbers only
                if os.path.exists(x): os.remove(x)
        with open(TSV, 'a') as f: f.write('\t'.join([P + a, str(s), str(em), loss] + out + men + [str(int(time.time() - t0))]) + '\n')
        print(P + a, s, loss, *out, *men, int(time.time() - t0), 's', flush=True)
sys.exit(bad)
