# ann.sh BIN LIST SYMBOL [EVENT]: samples by instruction, in order, those of the function
cd ~/pe; printf "pairbench 30000 5 g60.txt $2\nquit\n" | sudo env $RUSTDUCK_X RUSTDUCK_PAIR_LISTS=$RUSTDUCK_PAIR_LISTS RUSTDUCK_PAIR_OUT=/dev/null taskset -c 2 perf record -q -F 6000 -e ${4:-instructions:u} -o a.data ./bin-$1 > /dev/null 2>&1; sudo chmod 644 a.data
perf annotate -i a.data --stdio -s "$3" 2>/dev/null | grep -vE "^\s+0.00 +:? *$|^ *:? *$"
