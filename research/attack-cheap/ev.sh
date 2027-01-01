cd ~/agent-runs/attack-cheap/held
for n in "$@"; do ln -sf ~/agent-runs/h1024-land/work-h1024/net.bin $n.bin; for v in g19 g13; do echo "$n $v $(nice taskset -c 9,11 ./nnue-trainer eval --net $n.bin --val ~/rustduck-data/val-$v.bin --buckets 8 --king-buckets kb64-a --head pairwise-skip --rel full --rel-width 512 --threads 2 2>&1 | grep -o 'loss.*')"; done; done
