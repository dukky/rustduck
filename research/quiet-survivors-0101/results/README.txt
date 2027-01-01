pruned-truth.txt.gz: moves that the move count (L) or futility (F) prunes at depth 1-3, 1,200 searches of 25,000 nodes, one node in 24.
Made by main of 1 January 2027 with diag.patch; positions 4500-5699 of the judged-games set (our own games). Checks are left out.
N game depth alpha FEN                 a node (side to move in the FEN); alpha in internal units
move rule moves-searched-before child-value q history beats beats2
  child-value, q: minus alpha, for the mover: corrected value of the child; its quiescence (cut to the sign of the null-window answer)
  beats: a fresh unreduced search of the move at depth - 1 beats alpha. At depth 1 this is quiescence itself. beats2: the same 2 plies deeper.
