"""events.py CHEAP MAIN NETS: how well events are foretold at the main set's children (their lines come from 10,000-node searches). Log loss a piece x 1,000 and the share of the plain rate's loss that is saved."""
import sys
from lib import *
r, _ = load(sys.argv[1]); m, _ = load(sys.argv[2]); m = np.array(m); keep = np.load(sys.argv[1] + '.keep.npz')['keep']
i = np.flatnonzero(keep)[::4]; b = r['board'][i]; e = bits(r['ev'][i], 10); rate = np.array([[(e[..., j][b == c]).mean() if (b == c).any() else 0 for c in range(13)] for j in range(10)])
use = (m['check'] == 0) & (m['replies'] > 0); B = m['board'][use]; E = bits(m['ev'][use], 10); game = np.repeat(m['game'][use][:, None], 64, 1)[B > 0]
z = {k: np.load(f'{sys.argv[3]}/{k}:1:0:1.npz')['z'][use].astype('f4') for k in ('f:ev', 'b:ev', 'f:evshuf')}
ll = lambda p, y: -np.where(y, np.log(np.clip(p, 1e-4, 1)), np.log(np.clip(1 - p, 1e-4, 1)))
print('event | rate, % | loss of the rate by kind | saved by today\'s net [95%] | by board and present facts | by the layer taught shuffled events | net over board')
for j, n in enumerate(f'{x}, ply {p}' for p in (2, 4) for x in ('captured', 'lost a guard', 'gained a guard', 'line to the king', 'newly passed')):
    y = E[..., j][B > 0]; l0 = ll(rate[j][B[B > 0]], y); l = {k: ll(v[..., j][B > 0], y) for k, v in z.items()}; f = lambda a, c: '{:.1f}% [{:.1f}, {:.1f}]'.format(*[100 * q for q in boot(a - c, l0, game, 500)])
    print(f'{n} | {100 * y.mean():.2f} | {1000 * l0.mean():.2f} | {f(l0, l["f:ev"])} | {f(l0, l["b:ev"])} | {f(l0, l["f:evshuf"])} | {f(l["b:ev"], l["f:ev"])}')
