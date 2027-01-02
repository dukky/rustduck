"""judge.py DIR NEW OLD: the verdict of section 3. DIR/SET.NET = outputs of `evals` (f32, side to move), DIR/SET.rec = the records. Gains of NEW over OLD in % of the loss, paired, 95% by game."""
import sys
import numpy as np
D, new, old = sys.argv[1:4]
pop = np.array([bin(i).count("1") for i in range(65536)], np.uint8)
sig = lambda x: 1 / (1 + np.exp(-np.clip(x, -60, 60)))


def sums(v, lo=0, hi=32):
    r = np.fromfile(f"{D}/{v}.rec", np.uint8).reshape(-1, 32)
    men = pop[r[:, :8].copy().view("<u2").reshape(-1, 4)].sum(1).astype(int)
    sc, blk, res = r[:, 24:26].copy().view("<i2").ravel().astype(float), r[:, 27] == 1, r[:, 26] / 2
    t = 0.5 * np.where(blk, 1 - res, res) + 0.5 * sig(np.where(blk, -sc, sc) / 400)
    g = np.cumsum(np.r_[True, (men[1:] > men[:-1]) | (r[1:, 26] != r[:-1, 26])]) - 1
    m = (men >= lo) & (men <= hi)
    return [np.bincount(g, (sig(np.fromfile(f"{D}/{v}.{n}", np.float32).astype(float)) - t) ** 2 * m) for n in (new, old)]


def gain(sets, **k):
    """Mean gain over the sets; each set counts the same."""
    x, var = 0, 0
    for v in sets:
        a, b = sums(v, **k); A, B = a.sum(), b.sum()
        x += 100 * (1 - A / B) / len(sets); var += ((100 * (a - A / B * b) / B) ** 2).sum() / len(sets) ** 2
    return x, 1.96 * var ** 0.5


f = lambda g: f"{g[0]:+.2f} [{g[0] - g[1]:+.2f}, {g[0] + g[1]:+.2f}]"
L, O = ["val-t80-mar", "val-t80-oct23"], ["val-g13", "val-g19"]
mar, oct_, both, own = gain(L[:1]), gain(L[1:]), gain(L), gain(O)
print("March 2024 (beside the read months)   ", f(mar)); print("October 2023 (beside the unread months)", f(oct_))
print("BOTH, decides                         ", f(both)); print("own games                             ", f(own))
print("nearness of the month, half the difference:", f"{(oct_[0] - mar[0]) / 2:+.2f}")
for lo, hi in ((3, 14), (15, 26), (27, 32)):
    print(f"  {lo}-{hi} men, both Leela sets {f(gain(L, lo=lo, hi=hi))}, own {f(gain(O, lo=lo, hi=hi))}")
ok = own[0] >= -0.10 and mar[0] >= -0.10
print("VERDICT:", "PASSED, games next" if both[0] >= 0.25 and both[0] > both[1] and ok else "CLOSED for the last stage" if both[0] < 0.10 else "BETWEEN: no change of data now")
