# stat.sh BIN "LISTS": counters per evaluation (nine passes less one)
cd ~/agent-runs/pair-engine
export RUSTDUCK_PAIR_OUT=/dev/null
for L in $2; do for r in 1 9; do printf "pairbench 30000 $r g60.txt $L\nquit\n" > in$L.txt
~/agent-runs/speed/perf stat -x, -e cycles:u,instructions:u,branch-misses:u,L1-dcache-load-misses:u ./bin-$1 < in$L.txt 2>&1 >/dev/null | cut -d, -f1,3 | tr "\n" " "; echo " $L $r"; done; done
