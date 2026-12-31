"""choose.py: from the tuning run the best constants of each rule (first-move cut rate; ties to the earlier) -> held.arms (for shadow.py), held.names, live.arms (name:ARM:T)."""
import re, subprocess, sys
N, A = open('tune.names').read().strip().split(','), open('tune.arms').read().split()
t = subprocess.run([sys.executable, 'read.py', 'tune', ','.join(N)], capture_output=True, text=True).stdout; open('tune.result', 'w').write(t)
b = t.split('\nall nodes')[1].split('\ndepth')[0]; R = {m[1]: float(m[2]) for m in re.finditer(r'  (\S+) +([\d.]+)  [+-]', b)}
T = {m[1]: int(m[2]) for m in re.finditer(r'  (\S+) +threshold (-?\d+)', t)}; best = {}
for n in N:
    k = n.split('/')[0]
    if k not in best or R[n] > R[best[k]]: best[k] = n
# the control has the constants of the chosen `joint`
j = A[N.index(best['joint'])]; arms = {k: A[N.index(v)] for k, v in best.items()}; arms['shuffled'] = 's' + j[1:]
print({k: (best[k], R[best[k]], T[best[k]]) for k in best})
open('held.names', 'w').write(','.join(arms)); open('held.arms', 'w').write(' '.join(arms.values()))
open('live.arms', 'w').write(' '.join(f'{k}:{a}:{T[best[k]]}' for k, a in arms.items() if k != 'today'))
