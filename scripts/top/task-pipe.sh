# The detour through our own net must change nothing: nodes and moves of plain Rustduck. Then the time every other engine's evaluation takes.
s() { printf 'setoption name Hash value 64\nposition fen r1bq1rk1/pp2b1pp/n1pp1n2/3P1p2/2P1p3/2N1P2N/PP2BPPP/R1BQ1RK1 b - - 2 10\ngo nodes 25000\nposition fen 8/5k2/1pnrp1p1/p1p4p/P6P/4R1PK/1P3P2/4R3 b - - 1 38\ngo nodes 25000\nbench 8\nquit\n' | timeout 600 "$PWD/engines/rd11" | grep -E 'depth|bestmove|searched' | sed -E 's/(nps|time|hashfull) [0-9]+//g'; }
s > out/plain.txt
run() { local t=$(date +%s%N); RD_EXT_EVAL=$PWD/engines/$1 RD_EXT_MUL=$2 RD_EXT_KEY=$3 RD_EXT_END=$4 s > "out/$1.txt"; echo "$1: $(( ($(date +%s%N) - t) / 1000000 )) ms, $(grep -c . "out/$1.txt") lines, $(tail -1 "out/$1.txt")" | tee -a out/result.txt; }
run rd11 1 eval eval
cmp out/plain.txt out/rd11.txt && echo SAME | tee -a out/result.txt
tail -1 out/plain.txt | tee -a out/result.txt
run rd-dec13 0.990 eval eval; run rd-dec11 0.989 eval eval; run rd-nov5 0.430 eval eval
run gaia-4.5.2 0.533 "NNUE eval:" "Layer stack"; run triumviratus-9.0 0.480 "NNUE evaluation" "NNUE evaluation"
run stockfish-19 0.562 "NNUE evaluation" "Final evaluation"; run incipit-0.7.0 0.738 eval eval; run clover-9.1 0.973 "" ""
