# stat.sh BIN "LISTS" [EVENTS]: counters per evaluation (five passes less one); RUSTDUCK_PAIR_LISTS set
cd ~/pe; EV=${3:-cycles:u,instructions:u,branch-misses:u,L1-dcache-load-misses:u}
c=1
for L in $2; do (for r in 1 5; do printf "pairbench 30000 $r g60.txt $L\nquit\n" | sudo env RUSTDUCK_PAIR_LISTS=$RUSTDUCK_PAIR_LISTS RUSTDUCK_PAIR_OUT=/dev/null $RUSTDUCK_X taskset -c $c perf stat -x, -e $EV ./bin-$1 2>&1 >/dev/null | cut -d, -f1,3 | tr "\n" " "; echo " $L $r"; done > st.$c) & c=$((c+1)); [ $c -gt 7 ] && { wait; cat st.*; rm st.*; c=1; }; done; wait; cat st.* 2>/dev/null; rm -f st.*
