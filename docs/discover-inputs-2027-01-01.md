# A method that finds useful net inputs by itself (1 January 2027)

## 1. My own list of methods, written before reading the earlier attempts

Notation: a trained net gives y(p); its loss against the TRAINING target has slope r(p) and curvature h(p) in y.
J(p) is the slope of y with respect to the accumulator (one vector for each point of view). A candidate row x is a yes/no fact.

- **A. Price a zero row (coordinator's idea).** G_x = sum of r(p) J(p) over the positions where x holds. With the shared
  curvature C = mean of h J J' (one matrix, not one for each row), the predicted drop in loss is G' C^-1 G / (2 n). Noise:
  the product of two independent halves (G1' C^-1 G2), whose expected value is zero for a useless row.
- **B. Solve sets, not rows.** Rows overlap, so a sum of single prices is too high. Take a set (a family, or the best K
  rows) and fit its rows together against the frozen net with the slopes J held fixed. This is a plain linear problem;
  a few million positions of stochastic descent solve it, and the drop is read on OTHER positions. Price for a set = that drop.
- **C. Let the net choose.** Train one net on hashed "all pairs", with a penalty for each row in use; the survivors are
  the discovery. About 500 pairs hold in a position, so this costs some 30 times a normal net: only as a last step on a shortlist.
- **D. Grow from pairs to triples.** For the best pairs, split their positions by each third fact (another man, an empty
  square) and price the split: a third fact that changes G is worth a row of its own.
- **E. Kernel solve.** Family gain from ridge regression with kernel (shared facts) x (J.J). Exact, but limited to some
  50,000 positions; the number of judged positions was the weakness last time, so not first choice.
- **F. What the existing inputs already explain.** At a trained optimum G is zero for every existing row, so a candidate
  that only repeats them scores zero by itself. The curvature must be reduced though: a row that is nine tenths
  explained by the base has only a tenth of its positions' variance left to use.

Choice before reading: A as the wide sieve, B as the judge of sets, D to grow, all with the training target. Expected weak
point: the frozen net. New inputs also change what the OLD weights learn, and first-order prices cannot see that.
