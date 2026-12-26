#!/bin/bash
# cost.sh ROUNDS: interleaved bench of the probes, search cycles per node (start-up subtracted), 1 thread, AVX-512 and AVX2 paths
cd ~/agent-runs/net-inputs || exit 1
P=~/agent-runs/speed/perf; B=./rd
one() { REL_PROBE=$1; if [ "$1" = off ]; then unset REL_PROBE; else export REL_PROBE; fi
  printf "$2" | nice -n 10 taskset -c 10 $P stat -x, -e cycles:u,instructions:u $B 2>&1 >/dev/null | awk -F, '/cycles/{c=$1}/instructions/{i=$1}END{print c,i}'; }
for r in $(seq $1); do for isa in 512 2; do
  if [ $isa = 2 ]; then export RUSTDUCK_NO_AVX512=1 RUSTDUCK_NO_VNNI=1; else unset RUSTDUCK_NO_AVX512 RUSTDUCK_NO_VNNI; fi
  for m in off wide kinds:512 full:128 full:256 full:512 full:1536 off; do
    echo "$isa $m $(one $m 'quit\n') $(one $m 'bench 12\nquit\n')"
  done; done; done > cost.txt
echo COST_DONE >> cost.txt
