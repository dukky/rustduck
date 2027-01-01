#!/usr/bin/env python3
"""arms.py SEEDS H MILLIONS INPUTS LAYOUT...: small nets, one after the other. INPUTS: `pst` (pieces only) or `all` (attack inputs and pawn pairs).
results.tsv: inputs, layout, seed, H, millions, loss on H.bin and val-g13 (own best scale), seconds. What is there is not done again."""
import os, re, subprocess, sys, time
S3 = os.environ.get('S3')  # the less related data (docs/net-pairs-2027-01-01.md), every S3-th position
seeds, h, em, inp, arms = [int(x) for x in sys.argv[1].split(',')], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4], sys.argv[5:]
I = {'pst': [], 'all': ['--rel', 'full', '--rel-width', str(h // 2), '--rel-clip', '127', '--pawn-pairs', 'near']}[inp]
done = {tuple(l.split('\t')[:5]) for l in open('results.tsv')} if os.path.exists('results.tsv') else set()
for s in seeds:
    for a in arms:
        lab = str(em) + ('s' + S3 if S3 else '')
        if (inp, a, str(s), str(h), lab) in done: continue
        net = f'small/{inp}-{a}-s{s}-h{h}-{lab}.bin'; t0 = time.time(); os.makedirs('small', exist_ok=True); L = ['--king-buckets', 'file:lay/' + a]
        cmd = ['bin/t16', 'train', '--data', 'data/train3' if S3 else 'data/train', '--stream-stride', S3 or '1', '--out', net, '--hidden', str(h), '--buckets', '8', '--factorise', '--head', 'pairwise-skip', '--mirror', '--epochs', '1', '--epoch-size', str(em * 1000000), '--checkpoint', '/dev/null',
               '--lr', '1e-3', '--lr-end', '1e-5', '--lambda', '0.5', '--wdl-skip', '4', '--seed', str(s), '--threads', '6', '--shuffle-buffer', '8388608', '--ft-clip', '0.498039'] + I + L
        with open(net + '.log', 'w') as f: r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT)
        if r.returncode: print('FAILED', inp, a, s, open(net + '.log').read()[-500:], flush=True); continue
        out = []
        for v in ('H3.bin' if S3 else 'H.bin', 'val-g13.bin'):
            o = subprocess.run(['bin/t16', 'eval', '--net', net, '--val', f'data/{v}', '--buckets', '8', '--head', 'pairwise-skip', '--lambda', '0.5', '--best-scale', '--threads', '6'] + I + L, capture_output=True, text=True)
            m = re.search(r'best scale x[0-9.]+: loss ([0-9.]+)', o.stdout); out.append(m.group(1) if m else 'ERR ' + (o.stdout + o.stderr)[-300:].replace('\n', ' '))
        for e in (net[:-4] + '.e1.bin', net[:-4] + '.e1.bin.rel'):
            if os.path.exists(e): os.remove(e)
        with open('results.tsv', 'a') as f: f.write('\t'.join([inp, a, str(s), str(h), lab] + out + [str(int(time.time() - t0))]) + '\n')
        print(inp, a, s, h, lab, *out, int(time.time() - t0), 's', flush=True)
