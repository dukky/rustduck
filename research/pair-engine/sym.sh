# sym.sh BIN "LISTS": cycles per evaluation by function, for each list
cd ~/pe; i=1
for L in $2; do (printf "pairbench 30000 6 g60.txt $L\nquit\n" | sudo env $RUSTDUCK_X RUSTDUCK_PAIR_LISTS=$RUSTDUCK_PAIR_LISTS RUSTDUCK_PAIR_OUT=/dev/null taskset -c $i perf record -q -F 4000 -e ${EV:-cycles:u} -o p.$L ./bin-$1 > /dev/null 2>&1; sudo chmod 644 p.$L) & i=$((i+2)); [ $i -gt 7 ] && { wait; i=1; }; done; wait
for L in $2; do echo "== $L"; perf report -i p.$L --stdio --percent-limit 0.3 2>/dev/null | grep -E "%|count"; done
