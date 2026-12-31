"""acts.py: acts(fens) -> (the 2,048 numbers after the column pairs' look, uint8, side to move first; static value in cp for the side to move)"""
import subprocess, tempfile, os, numpy as np
def acts(F):
    A, V = [], []
    for i in range(0, len(F), 20000):
        with tempfile.NamedTemporaryFile('w', dir='.', suffix='.fen', delete=False) as h: h.write('\n'.join(F[i:i + 20000]) + '\n')
        o = subprocess.run(['./bin/acts'], input=f'acts {h.name}\nquit\n', capture_output=True, text=True).stdout.split('\n'); os.unlink(h.name); o = [l.split() for l in o if len(l) > 1000]
        assert len(o) == len(F[i:i + 20000]), (len(o), len(F[i:i + 20000]))
        A.append(np.array([np.frombuffer(bytes.fromhex(l[0]), np.uint8) for l in o])); V += [int(l[1]) for l in o]
    return np.concatenate(A), np.array(V, float)
