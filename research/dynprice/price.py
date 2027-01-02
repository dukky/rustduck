"""price.py ENGINE NODES ROUNDS CPU MODE...: processor time of fixed-node searches of the 60 game positions in g60.txt, one process a mode and round, the modes in turn (order
reversed every other round), pinned to CPU. Checks that all modes search the same. Mode = RUSTDUCK_DYNPRICE, with `n` behind it: 256-bit kernels. First mode = base; a or b behind a mode: the same again under another name, a null."""
import os, random, statistics, subprocess, sys
e, nodes, rounds, cpu, modes = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5:]; assert len(set(modes)) == len(modes)
fens = [l.strip() for l in open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'g60.txt')) if l.strip()]
inp = 'uci\nsetoption name OwnBook value false\nsetoption name Hash value 64\nisready\n' + ''.join(f'ucinewgame\nposition fen {f}\ngo nodes {nodes}\n' for f in fens) + 'quit\n'
T, seen = {m: [] for m in modes}, set()
for r in range(rounds):
    for m in modes if r % 2 == 0 else modes[::-1]:
        env = dict(os.environ, RUSTDUCK_DYNPRICE=m.rstrip('abn'), **({'RUSTDUCK_DYNPRICE_256': '1'} if m.endswith('n') else {}))
        a = os.times(); o = subprocess.run(['taskset', '-c', cpu, e], input=inp, capture_output=True, text=True, env=env).stdout; b = os.times()
        T[m].append(b.children_user + b.children_system - a.children_user - a.children_system)
        last = [l for l in o.splitlines() if l.startswith('bestmove')]; assert len(last) == 60, o[-300:]
        seen.add('|'.join(last) + '|'.join(l.split(' nodes ')[1].split()[0] for l in o.splitlines() if ' nodes ' in l))
assert len(seen) == 1, 'the searches differ'
b = T[modes[0]]; print(modes[0], f'{statistics.median(b):.3f} s')
for m in modes[1:]:
    d = [100 * (y / x - 1) for x, y in zip(b, T[m])]; rng = random.Random(1); bs = sorted(statistics.mean(rng.choices(d, k=len(d))) for _ in range(2000))
    print(f'{m}: {statistics.mean(d):+.2f}% [{bs[50]:+.2f}, {bs[1949]:+.2f}], median {statistics.median(d):+.2f}%')
