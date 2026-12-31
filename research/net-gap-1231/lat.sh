#!/bin/bash
# Cost of a search with an outside evaluation, pinned to one core and not.
cd ~/netgap; export RD_EXT_MUL=1
t() { export RD_EXT_EVAL=$PWD/eng/$1 RD_EXT_KEY="$2" RD_EXT_END="$3" RD_EXT_VIEW=$4; for p in "" "taskset -c 1"; do a=$(date +%s%N); (printf 'position fen r1bq1rk1/pp2b1pp/n1pp1n2/3P1p2/2P1p3/2N1P2N/PP2BPPP/R1BQ1RK1 b - - 2 10\ngo nodes 50000\n'; sleep 0) | $p timeout 100 eng/rd > /dev/null; echo "$1 [$p] $(( ($(date +%s%N) - a) / 1000000 )) ms"; done; }
N="NNUE evaluation"
t triumviratus-9.0 "$N" "$N"; t coda-0.9.5 "$N" "$N" w; t obsidian-16.0 Evaluation: Evaluation: w; t plentychess-8.0.0 "" ""; t reckless-0.9.0 "" "" w; t caissa-2.0 Evaluation: W:; t integral-8 "info cp" "info normalized"; t gaia-4.5.2 "NNUE eval:" "Layer stack"; t viridithas-20 "" ""
a=$(date +%s%N); printf 'position fen r1bq1rk1/pp2b1pp/n1pp1n2/3P1p2/2P1p3/2N1P2N/PP2BPPP/R1BQ1RK1 b - - 2 10\ngo nodes 50000\n' | eng/plain >/dev/null; echo "plain $(( ($(date +%s%N) - a) / 1000000 )) ms"
