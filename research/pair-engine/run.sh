# run.sh BIN OUT NODES ROUNDS PASSES LISTS(indices) PAIR_LISTS: three at once
cd ~/pe; export RUSTDUCK_PAIR_LISTS=$7
for i in $(seq 1 $5); do for c in 1 2 3; do (printf "pairbench $3 $4 ${G:-g60.txt} $6\nquit\n" | RUSTDUCK_PAIR_OUT=$2-$i$c.tsv taskset -c $c ./bin-$1 > /dev/null) & done; wait; done; echo done
