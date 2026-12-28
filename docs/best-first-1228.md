# best-first-1228: bars, fixed 28 Dec 2026 before any result
Loss = win-chance points (logistic, 300 cp) against the best candidate, judged by separate cold searches of 2M nodes a move (ceiling) or 1M (live).
Ceiling (400 roots, one per book line, six root moves, tree of 6x4x3x3, budgets 500..128k):
1. RAW (the brief): least cost of any allocation whose minimax picks a move no worse than ordinary-N's: pass if <= 25% of N; closed at >= 50%.
2. WHERE, not WHEN: that cost must be at most half of the ordinary search stopped with the same hindsight, and half of random order with the same hindsight.
3. NOT LUCK: allocation chosen on searches A, values taken from repeated searches B (evals +-3 cp noise): smallest budget whose loss is <= ordinary-N's must be <= 25% of N. Control: the same for a random other target move must do clearly worse.
Idea stays alive only with 1 and 3; 2 says how much belongs to the top tree and not to time management.
Live rules (N = 100k, then 1M), half the positions to choose settings, other half to report: a rule passes when its loss minus ordinary's is <= 0 with the interval's upper end under a quarter of the 50k->100k gain. Controls: never splitting must equal ordinary; random leaf and equal shares; planted effect: ordinary at 2N must show as better.
