"""arms.py SEEDS H ARM...: small nets of 100 million positions one after the other, then the losses on both held-out sets; a line a net in results.tsv
(arm, seed, H, loss on H, loss on V, seconds). What is there is not done again. Recipe and data of research/cheap-inputs/arms.py."""
import os, re, subprocess, sys, time
T, D, N = os.path.expanduser(os.environ.get('TR', '~/wings/target/release/nnue-trainer')), 'data', os.environ.get('THREADS', '6')
seeds, h, arms = [int(x) for x in sys.argv[1].split(',')], int(sys.argv[2]), sys.argv[3:]
F = ['--rel', 'full', '--rel-width', str(h // 2), '--rel-clip', '127', '--pawn-pairs', 'near', '--pair-cols', str(h // 16), '--hot', 'files', '--hot-side', 'right']
def W(forms, *more): return F + ['--wings', forms, *more]
WHOLE, ALL = ['--wings-whole', '--wings-size', '128,64'], 'gate,col,sum,add'
A = {'F': F, 'whole-gate1': W('gate', '--wings-gates', '0', *WHOLE), 'whole-col': W('col', *WHOLE), 'whole-all': W(ALL, '--wings-gates', '0', *WHOLE),
     'gate': W('gate'), 'gate1': W('gate', '--wings-gates', '0'), 'col': W('col'), 'sum': W('sum'), 'add': W('add'), 'gate+col': W('gate,col'), 'gate+sum': W('gate,sum'), 'all': W(ALL), 'facts-gate': W('gate', '--wings-whole', '--wings-facts'), 'facts-col': W('col', '--wings-whole', '--wings-facts'), 'facts-sum': W('sum', '--wings-whole', '--wings-facts'), 'facts-add': W('add', '--wings-whole', '--wings-facts'), 'rams': F + ['--heads', 'rams'], 'heads16': F}
for k in list(A): A['told-' + k], A['fast-' + k] = A[k] + ['--wings-told'], A[k] + ['--wings-fast', '4']
for k in list(A): A['twin-' + k] = A[k] + ['--wings-donor', 'data/donor.bin']
for k in list(A): A['plant-' + k] = A[k] + ['--wings-plant', '0.15']
done = {tuple(l.split('\t')[:3]) for l in open('results.tsv')} if os.path.exists('results.tsv') else set()
# WARM=NET: starts from that net (seed and width put in for {s} and {h}), at half the learning rate; the names get `warm-` in front.
warm = os.environ.get('WARM')
# MILLION=300: as many positions (100 otherwise); the names get `300m-` in front.
million = os.environ.get('MILLION', '100')
for s in seeds:
    for a in arms:
        kind, a = a, ('warm-' if warm else '') + (million + 'm-' if million != '100' else '') + a
        if (a, str(s), str(h)) in done: continue
        b = '16' if 'rams' in kind or 'heads16' in a else '8'
        net = f'nets/{a}-s{s}-h{h}.bin'; t0 = time.time()
        shape = ['--buckets', b, '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', N]
        cmd = [T, 'train', '--data', D + '/train', '--out', net, '--hidden', str(h), *shape, '--factorise', '--mirror', '--epochs', '1', '--epoch-size', million + '000000',
               '--lr', '1e-3', '--lr-end', '1e-5', '--wdl-skip', '4', '--seed', str(s), '--shuffle-buffer', '8388608', '--ft-clip', '0.498039'] + A[kind]
        if warm: cmd += ['--init', warm.format(s=s, h=h)]; cmd[cmd.index('--lr') + 1] = '5e-4'; cmd[cmd.index('--seed') + 1] = str(s + 50)
        with open(net + '.log', 'w') as f: r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT)
        if r.returncode: print('FAILED', a, s, open(net + '.log').read()[-500:], flush=True); continue
        out = []
        for v in ('H.bin', 'val-g13.bin'):
            o = subprocess.run([T, 'eval', '--net', net[:-4] + '.e1.bin', '--val', f'{D}/{v}', *shape, '--best-scale'] + A[kind], capture_output=True, text=True)
            m = re.search(r'best scale x[0-9.]+: loss ([0-9.]+)', o.stdout)
            out.append(m.group(1) if m else 'ERR ' + (o.stdout + o.stderr)[-300:].replace('\n', ' '))
        with open('results.tsv', 'a') as f: f.write('\t'.join([a, str(s), str(h)] + out + [str(int(time.time() - t0))]) + '\n')
        print(a, s, h, *out, int(time.time() - t0), 's', flush=True)
