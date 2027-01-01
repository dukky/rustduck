"""gap.py ARM,SEED,WIDTH ...|all : loss of finished nets on a sample of their own training positions (T) and on the held-out set (HS), both drawn with the trainer's own filter (--wdl-skip 4).
Appends to gap.tsv: arm, seed, width, loss on T, loss on HS. What is there is not done again. One thread, low priority: it runs beside training."""
import os, re, subprocess, sys
sys.argv, want = ['arms.py', '0', '128', '1', '100'], sys.argv[1:]
src = open('arms.py').read(); src = src[:src.index('done = {tuple(')]
if not os.path.exists('data/T.bin'):
    open('data/T.list', 'w').write(''.join(f'data/train/{f}\n' for f in sorted(os.listdir('data/train')))); open('data/HS.list', 'w').write('data/H.bin\n')
T0 = os.path.expanduser('~/cheap/target-f/release/nnue-trainer')
for x in ('T', 'HS'):
    if not os.path.exists(f'data/{x}.bin'): subprocess.run(['nice', '-n', '19', T0, 'sample', '--list', f'data/{x}.list', '--n', '1000000', '--seed', '7', '--wdl-skip', '4', '--out', f'data/{x}.bin'], check=True)
done = {tuple(l.split('\t')[:3]) for l in open('gap.tsv')} if os.path.exists('gap.tsv') else set()
rows = [l.split('\t')[:3] for l in open('results.tsv')]
for a, s, h in rows:
    if want != ['all'] and ','.join((a, s, h)) not in want or (a, s, h) in done or (want == ['all'] and h == '128') or a.startswith('plant'): continue
    sys.argv[2] = h; env = {}; exec(src, env)
    b = '16' if a in ('heads16', 'wings-H', 'rams-H') else '8'; out = []
    for x in ('T', 'HS'):
        o = subprocess.run(['nice', '-n', '19', T0, 'eval', '--net', f'nets/{a}-s{s}-h{h}-1x100.e1.bin', '--val', f'data/{x}.bin', '--buckets', b, '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', '1'] + env['A'][a], capture_output=True, text=True)
        m = re.search(r'loss ([0-9.]+)', o.stdout); out.append(m.group(1) if m else 'ERR ' + (o.stdout + o.stderr)[-200:].replace('\n', ' '))
    open('gap.tsv', 'a').write('\t'.join([a, s, h] + out) + '\n'); print(a, s, h, *out, flush=True)
