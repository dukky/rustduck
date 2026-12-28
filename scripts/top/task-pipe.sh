# The detour through our own net must change nothing: nodes and moves of plain Rustduck. Also evaluations and time per search.
export RD_EXT_KEY=eval RD_EXT_END=eval RD_EXT_MUL=1
s() { printf 'setoption name Hash value 64\nposition fen r1bq1rk1/pp2b1pp/n1pp1n2/3P1p2/2P1p3/2N1P2N/PP2BPPP/R1BQ1RK1 b - - 2 10\ngo nodes 25000\nposition fen 8/5k2/1pnrp1p1/p1p4p/P6P/4R1PK/1P3P2/4R3 b - - 1 38\ngo nodes 25000\nbench 9\nquit\n' | "$PWD/engines/rd11" | grep -E 'depth|bestmove|searched' | sed -E 's/(nps|time|hashfull) [0-9]+//g'; }
s > out/plain.txt; RD_EXT_EVAL=$PWD/engines/rd11 s > out/piped.txt
cmp out/plain.txt out/piped.txt && echo SAME | tee out/result.txt; tail -3 out/plain.txt
