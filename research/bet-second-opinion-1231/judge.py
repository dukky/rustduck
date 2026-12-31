"""judge.py: judges every move of need.txt (id TAB move) that judged.txt (id|move TAB plenty TAB obsidian, centipawns for the opponent) lacks. 4 processes, resumes."""
import gzip, json, multiprocessing as mp, os, subprocess
H = os.path.expanduser('~/so/judges/'); B = [H + 'p/plenty', H + 'o/obsidian']
def start(b):
    p = subprocess.Popen([b], stdin=-1, stdout=-1, stderr=subprocess.DEVNULL, text=True, errors='replace')
    p.stdin.write('setoption name Threads value 1\nsetoption name Hash value 64\nisready\n'); p.stdin.flush()
    while not (l := p.stdout.readline()).startswith('readyok'):
        if not l: raise SystemExit('judge died')
    return p
def val(p, x, m, n=1000000):
    p.stdin.write('ucinewgame\nposition fen ' + x['fen'] + ' moves ' + ' '.join(x['mv'] + [m]) + f'\ngo nodes {n}\n'); p.stdin.flush(); s = None
    while not (l := p.stdout.readline()).startswith('bestmove'):
        if not l: raise SystemExit('judge died')
        t = l.split()
        if l.startswith('info') and 'score' in t and 'lowerbound' not in t and 'upperbound' not in t:
            i = t.index('score'); v = int(t[i + 2]); s = v if t[i + 1] == 'cp' else (30000 - v if v > 0 else -30000 - v)
    return s
def work(todo, q):
    e = [start(b) for b in B]
    for x, m in todo: q.put(f"{x['id']}|{m}\t{val(e[0], x, m)}\t{val(e[1], x, m)}")
    q.put(None); [p.kill() for p in e]
if __name__ == '__main__':
    X = {x['id']: x for x in map(json.loads, gzip.open('pick.jsonl.gz', 'rt'))}
    have = {l.split('\t')[0] for l in open('judged.txt')} if os.path.exists('judged.txt') else set()
    todo = [(X[i], m) for i, m in (l.rstrip('\n').split('\t') for l in open('need.txt')) if f'{i}|{m}' not in have]
    print(len(todo), 'to judge', flush=True); q = mp.Queue(); ps = [mp.Process(target=work, args=(todo[a::4], q)) for a in range(4)]; [p.start() for p in ps]; end = 0
    with open('judged.txt', 'a', buffering=1) as o:
        while end < 4:
            r = q.get(timeout=900)
            if r is None: end += 1
            else: o.write(r + '\n')
