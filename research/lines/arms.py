"""arms.py SEEDS H EPOCHM ARM...: trains each arm for each seed (4 threads), then the losses at the best scale on both held-out sets, with each position's error
in err/ (float32). results.tsv gets a line a net: arm, seed, columns,
millions, training loss, loss on H, on V, seconds. Data: 400 million positions, one in three read (net-pairs-0101's `s3`). What is there is not done again. Recipe of research/cheap-inputs/arms.py."""
import os, re, subprocess, sys, time
T, D = './nnue-trainer', 'data'
seeds, h, em, arms = [int(x) for x in sys.argv[1].split(',')], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4:]
REL = ['--rel', 'full', '--rel-width', str(h // 2), '--rel-clip', '127']
B = REL + ['--pawn-pairs', 'near', '--pair-cols', str(h // 16), '--hot', 'files', '--hot-side', 'right']  # the base: as planned for the next net
S = 'a7+seen'
# The control (+draw) reads the vocabulary of the lines themselves.
def L(s, *more): return B + ['--lines', s, '--lines-vocab', f'voc/{s.replace("+draw", "")}.voc'] + list(more)
PL, P2 = ['--lines-plant', '0.05'], ['--lines-plant', '0.02']
A = {'nofiles': REL + ['--pawn-pairs', 'near', '--pair-cols', str(h // 16)], 'base': B, 'xray': B + ['--xray'],
     'line': L(S), 'line-enc': L(S, '--lines-encoder', 'both'), 'two': L(S + '+two'), 'mix': L(S + '+draw'), 'line-S': L(S, '--lines-into', 's'),
     'line-1': L(S, '--lines-cols', str(h // 32)), 'line-2': L(S, '--lines-cols', str(h // 16)), 'mix-1': L(S + '+draw', '--lines-cols', str(h // 32)),
     'two-1': L(S + '+two', '--lines-cols', str(h // 32)), 'plant-base': B + PL, 'plant-line': L(S) + PL, 'plant2-base': B + P2, 'plant2-line': L(S) + P2,
     'drop': B + ['--rel-drop', 'sliders'], 'drop+line': L(S, '--rel-drop', 'sliders'), 'drop+two': L(S + '+two', '--rel-drop', 'sliders'), 'norel': B + ['--rel-drop', 'all'],
     'drop+line-2': L(S, '--rel-drop', 'sliders', '--lines-cols', str(h // 16)), 'drop+mix-2': L(S + '+draw', '--rel-drop', 'sliders', '--lines-cols', str(h // 16)), 'drop+two-2': L(S + '+two', '--rel-drop', 'sliders', '--lines-cols', str(h // 16)),
     'xray+line': L(S, '--xray')}
os.makedirs('err', exist_ok=True); os.makedirs('nets', exist_ok=True)
done = {tuple(l.split('\t')[:4]) for l in open('results.tsv')} if os.path.exists('results.tsv') else set()
for s in seeds:
    for a in arms:
        if (a, str(s), str(h), str(em)) in done: continue
        name = f'{a}-s{s}-h{h}-{em}'; net = f'nets/{name}.bin'; t0 = time.time()
        shape = ['--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', '4']
        cmd = [T, 'train', '--data', D + '/train3', '--stream-stride', '3', '--out', net, '--hidden', str(h)] + shape + ['--factorise', '--mirror', '--epochs', '1', '--epoch-size', str(em * 1000000),
               '--lr', '1e-3', '--lr-end', '1e-5', '--wdl-skip', '4', '--seed', str(s), '--shuffle-buffer', '8388608', '--ft-clip', '0.498039', '--checkpoint', '/dev/null'] + A[a]
        with open(net + '.log', 'w') as f: r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT)
        if r.returncode: print('FAILED', a, s, open(net + '.log').read()[-500:], flush=True); continue
        out = [re.search(r'^epoch 1 .* train ([0-9.]+)', open(net + '.log').read(), re.M).group(1)]
        for v in ('H3', 'val-g13'):
            o = subprocess.run([T, 'eval', '--net', net[:-4] + '.e1.bin', '--val', f'{D}/{v}.bin', '--best-scale', '--dump', f'err/{name}.{v}'] + shape + A[a], capture_output=True, text=True)
            m = re.search(r'best scale x[0-9.]+: loss ([0-9.]+)', o.stdout)
            out.append(m.group(1) if m else 'ERR ' + (o.stdout + o.stderr)[-300:].replace('\n', ' '))
        if any(x.startswith('ERR') for x in out): print('FAILED eval', a, s, out, flush=True); continue
        for x in (net, net + '.rel', net + '.thr'):
            if os.path.exists(x): os.remove(x)
        with open('results.tsv', 'a') as f: f.write('\t'.join([a, str(s), str(h), str(em)] + out + [str(int(time.time() - t0))]) + '\n')
        print(a, s, *out, int(time.time() - t0), 's', flush=True)
