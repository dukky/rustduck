"""arms.py SEEDS WIDTH EPOCHM ARM...: trains each arm for each seed, then its losses on H and V (best scale); a line a net in results.tsv
(arm, seed, width, millions, H, V, seconds), the losses by blocks of 512 positions in blocks/. What is there is not done again. T = threads.
An arm is BASE[+part...]: base (relations, narrow pawn pairs, file facts), ap32 (all pairs on 32 columns of each half), ... see `args`."""
import os, re, subprocess, sys, time
T = os.path.expanduser(os.environ.get('TR', '~/netpairs/nnue-trainer')); D = 'data'; N = os.environ.get('T', '4')
seeds, h, em, arms = [int(x) for x in sys.argv[1].split(',')], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4:]
def args(a):
    """relw = columns that relations feed (half of 128 for the widths of the ladder; `w192` keeps that half)."""
    parts = a.split('+'); o = []; w = h
    R = ['--rel', 'full', '--rel-width', str(w // 2), '--rel-clip', '127', '--pawn-pairs', 'near', '--pair-cols', str(w // 16), '--hot', 'files', '--hot-side', 'right']
    assert parts[0] == 'base', a
    o += R
    for p in parts[1:]:
        if p in ('s3', 's8'): continue  # less related data: see `cmd`
        if re.fullmatch(r'ap\d+', p): o += ['--ap', p[2:]]
        elif p == 'sh': o += ['--ap-shared']
        elif re.fullmatch(r'k\d+', p): o += ['--ap-ridge', str(10 ** int(p[1:]))]
        elif p.startswith('l') and p[1:].replace('.', '').replace('e-', '').isdigit(): o += ['--ap-lambda', p[1:]]
        elif p == 'twin': o += ['--ap-twin', D + '/donor.bin']
        elif p == 'pool': o += ['--ap', str(w // 4), '--ap-at', '0', '--ap-rel', '--ap-mute-rel', '--ap-flat']  # one pool of relations and pairs, on the relations' columns
        elif p == 'flat': o += ['--ap-flat']
        elif p == 'norel': o += ['--ap-mute-rel']
        elif p == 'left': o += ['--ap-at', '0']
        elif p.startswith('list:'): o += ['--ap-list', p[5:]]
        elif p == 'oracle': raise SystemExit('oracle: by hand')
        elif p.startswith('plant'): o += ['--ap-plant', open('plants.txt').read().strip()]
        else: raise SystemExit('part ' + p)
    return o
done = {tuple(l.split('\t')[:4]) for l in open('results.tsv')} if os.path.exists('results.tsv') else set()
os.makedirs('nets', exist_ok=True); os.makedirs('blocks', exist_ok=True)
for a in arms:
    for s in seeds:
        if (a, str(s), str(h), str(em)) in done: continue
        name = f"{a.replace('/', '_').replace(':', '-')}-s{s}-h{h}-{em}"; net = f'nets/{name}.bin'; last = net[:-4] + '.e1.bin'; t0 = time.time(); A = args(a)
        cmd = [T, 'train', *next((['--data', f'{D}/train{k}', '--stream-stride', k] for k in '38' if 's' + k in a.split('+')), ['--data', D + '/train']), '--out', net, '--hidden', str(h), '--buckets', '8', '--king-buckets', 'kb8m', '--factorise', '--head', 'pairwise-skip', '--mirror', '--epochs', '1', '--epoch-size', str(em * 1000000),
               '--lr', '1e-3', '--lr-end', '1e-5', '--lambda', '0.5', '--wdl-skip', '4', '--seed', str(s), '--threads', N, '--shuffle-buffer', '8388608', '--ft-clip', '0.498039', '--checkpoint', '/dev/null'] + A
        with open(net + '.log', 'w') as f: r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT)
        if r.returncode: print('FAILED', a, s, open(net + '.log').read()[-500:], flush=True); continue
        out = []
        for k, v in (('H', 'H8.bin' if os.environ.get('H8') else 'H.bin'), ('V', 'val-g13.bin')):
            o = subprocess.run([T, 'eval', '--net', last, '--val', f'{D}/{v}', '--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--best-scale', '--blocks', f'blocks/{name}.{k}', '--threads', N] + A, capture_output=True, text=True)
            m = re.search(r'best scale x[0-9.]+: loss ([0-9.]+)', o.stdout); out.append(m.group(1) if m else 'ERR ' + (o.stdout + o.stderr)[-300:].replace('\n', ' '))
        with open('results.tsv', 'a') as f: f.write('\t'.join([a, str(s), str(h), str(em)] + out + [str(int(time.time() - t0))]) + '\n')
        if os.path.exists(net): os.remove(net)  # the same net as `last`
        if os.path.exists(net + '.rel'): os.remove(net + '.rel')
        print(a, s, *out, int(time.time() - t0), 's', flush=True)
