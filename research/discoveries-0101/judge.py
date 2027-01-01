"""judge.py: value of every move that any arm chose (two outside engines, 1M nodes after the move; they only judge). Resumes.
judged.txt: root|move TAB first TAB second, centipawns for the opponent. Usage: judge.py KINDS(comma) [ARMS(regex)]"""
import glob, multiprocessing as mp, os, re, subprocess, sys
H0 = os.path.expanduser(os.environ.get('DISC_DIR', '~/disc')) + '/'; H = os.environ.get('JUDGE_DIR', H0) + '/'; B = [H0 + 'judges/p/plenty', H0 + 'judges/o/obsidian']
def start(b):
    p = subprocess.Popen([b], stdin=-1, stdout=-1, stderr=subprocess.DEVNULL, text=True, errors='replace')
    p.stdin.write('setoption name Threads value 1\nsetoption name Hash value 64\nisready\n'); p.stdin.flush()
    while not (l := p.stdout.readline()).startswith('readyok'):
        if not l: raise SystemExit('judge died')
    return p
def val(p, pos, m, n=1000000):
    p.stdin.write(f'ucinewgame\n{pos} {m}\ngo nodes {n}\n'); p.stdin.flush(); s = None
    while not (l := p.stdout.readline()).startswith('bestmove'):
        if not l: raise SystemExit('judge died')
        t = l.split()
        if l.startswith('info') and 'score' in t and 'lowerbound' not in t and 'upperbound' not in t:
            i = t.index('score'); v = int(t[i + 2]); s = v if t[i + 1] == 'cp' else (30000 - v if v > 0 else -30000 - v)
    return s
def work(todo, q):
    e = [start(b) for b in B]
    for k, pos, m in todo: q.put(f"{k}|{m}\t{val(e[0], pos, m)}\t{val(e[1], pos, m)}")
    q.put(None); [p.kill() for p in e]
if __name__ == '__main__':
    os.chdir(H); kinds = sys.argv[1].split(',')
    pos = {l.split('\t')[0]: l.split('\t')[1] for f in glob.glob('g?.txt') for l in open(f) if l.count('\t') == 3}
    have = {l.split('\t')[0] for l in open('judged.txt')} if os.path.exists('judged.txt') else set()
    todo, seen = [], set()
    for f in sorted(glob.glob('a?.txt')):
        for l in open(f):
            k, kind, r = l.rstrip('\n').split('\t')
            if kind not in kinds: continue
            for w in r.split():
                n, v = w.split('=')
                if re.fullmatch(sys.argv[2], n) if len(sys.argv) > 2 else n in ('A', 'B') or re.match(r'(zero|P\d|H\d|N\d|S\d|T\d|R\d|HR|NR|L|I|.plant|.fix|.rnd|.push|iI|iR)', n): 
                    m = v.split(':')[0]
                    if m != '-' and (k, m) not in seen and f'{k}|{m}' not in have: seen.add((k, m)); todo.append((k, pos[k], m))
    print(len(todo), 'to judge', flush=True); q = mp.Queue(); N = int(os.environ.get('JUDGE_N', 2))
    ps = [mp.Process(target=work, args=(todo[a::N], q)) for a in range(N)]; [p.start() for p in ps]; end = 0
    with open('judged.txt', 'a', buffering=1) as o:
        while end < N:
            r = q.get(timeout=900)
            if r is None: end += 1
            else: o.write(r + '\n')
