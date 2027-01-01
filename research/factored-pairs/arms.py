"""arms.py SEEDS MILLIONS ARM...: as research/net-pairs/arms.py (the version arms3.py that trained the nets to compare with: same data,
recipe, seed), 256 columns. Trains each arm for each seed on data/train3, one position in three, then the losses at the best scale
on H (as the finished nets), H3 (H without the positions that are in the training data) and V, and by men on H3. A line a net in results.tsv:
arm, seed, millions, training loss, H, H3, V, H3 by men (3-12, 13-24, 25-32), seconds. What is there is not done again.
Arms: base; fac1, fac2 (products a lane); lin1 (the numbers of fac1 without the product); fac2r3 etc.: their step 3 times the net's; w288 (32 more ordinary columns: as many
weights as fac2, twice those of fac1); flat (only `old`: the finished net with all pairs, judged by this build). `old:ARM` judges old/ARM.e1.bin, trains nothing."""
import os, re, subprocess, sys, time
T, L = './nnue-trainer', 'data'; N = os.environ.get('T', '4')
VAL = [('H', L + '/H.bin'), ('H3', L + '/H3.bin'), ('V', L + '/val-g13.bin'), ('H8', L + '/H8.bin')]
VAL = [(v, f) for v, f in VAL if os.path.exists(f) and (v in os.environ.get('VALS', 'H H3 V H8').split())]  # H8: H without the positions in train8
R = ['--rel', 'full', '--rel-width', '128', '--rel-clip', '127', '--pawn-pairs', 'near', '--pair-cols', '16', '--hot', 'files', '--hot-side', 'right']
A = {'base': (256, []), 'fac1': (256, ['--fac', '1']), 'fac2': (256, ['--fac', '2']), 'lin1': (256, ['--fac', '1', '--fac-plain']), 'w288': (288, []),
     'flat': (256, ['--ap', '32', '--ap-shared', '--ap-flat'])}
S = ['--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', N]
for a in ('fac1', 'fac2', 'lin1'):
    for r in (3, 10): A[f'{a}r{r}'] = (256, A[a][1] + ['--fac-rate', str(r)])
A['fast3'] = (256, ['--fast-rows', '3'])  # the shared piece rows step as far as with lin1r3's parts together, inside the ordinary clip
seeds, em, arms = [int(x) for x in sys.argv[1].split(',')], int(sys.argv[2]), sys.argv[3:]
done = {tuple(l.split('\t')[:3]) for l in open('results.tsv')} if os.path.exists('results.tsv') else set()
for d in ('nets', 'blocks'): os.makedirs(d, exist_ok=True)
bad = 0
for s in seeds:
    for a in arms:
        if (a, str(s), str(em)) in done: continue
        k = a.split(':')[-1]; h, more = A[k.split('+')[0]]; d = '8' if k.endswith('+s8') else '3'  # +s8: train8, one in eight
         name = f"{a.replace(':', '-')}-s{s}-{em}"; net = f'nets/{name}.bin'; last = f'nets/{name}.e1.bin'; t0 = time.time(); loss = '-'
        if a.startswith('old:'): last = f'old/{k}.e1.bin'
        else:
            cmd = [T, 'train', '--data', L + '/train' + d, '--stream-stride', d, '--out', net, '--hidden', str(h), '--factorise', '--mirror', '--epochs', '1', '--epoch-size', str(em * 1000000),
                   '--lr', '1e-3', '--lr-end', '1e-5', '--wdl-skip', '4', '--seed', str(s), '--shuffle-buffer', '8388608', '--ft-clip', '0.498039', '--checkpoint', '/dev/null'] + S + R + more
            with open(net + '.log', 'w') as f: r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT)
            t = open(net + '.log').read(); m = re.search(r'^epoch 1 .* train ([0-9.]+)', t, re.M)
            if r.returncode or not m: print('FAILED', a, s, t[-500:], flush=True); bad = 1; continue
            loss = m.group(1)
            for x in (net, net + '.rel'):  # the same as `last`
                if os.path.exists(x): os.remove(x)
        out, men = [], []
        for v, f in VAL:
            o = subprocess.run([T, 'eval', '--net', last, '--val', f, '--best-scale', '--blocks', f'blocks/{name}.{v}'] + S + R + more, capture_output=True, text=True)
            m = re.search(r'best scale x[0-9.]+: loss ([0-9.]+)', o.stdout); b = re.findall(r'\d+-\d+: \d+ ([0-9.]+)', o.stdout)
            if o.returncode or not m or len(b) != 3: break
            out.append(m.group(1))
            if v == 'H3': men = b
        if len(out) != len(VAL): print('FAILED eval', a, s, (o.stdout + o.stderr)[-500:], flush=True); bad = 1; continue
        with open('results.tsv', 'a') as f: f.write('\t'.join([a, str(s), str(em), loss] + out[:3] + men + out[3:] + [str(int(time.time() - t0))]) + '\n')
        print(a, s, loss, *out, *men, int(time.time() - t0), 's', flush=True)
sys.exit(bad)
