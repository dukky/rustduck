cd ~/so; until grep -q BUILT build.log; do sleep 3; done
export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_BUILD_JOBS=2
cd src; git checkout -q -f 8a962e11; git apply ../trace.patch; python3 ../noise.patch.py .; nice -n 19 cargo build --release -q --target-dir ../t 2>&1 | grep -A9 ^error; cp ../t/release/rustduck ../bin/trace; git checkout -q -f 8a962e11; cd ..
for x in main trace; do echo $x $(echo bench | bin/$x | grep -i nodes | tail -1); done; echo noise $(echo bench | RUSTDUCK_ENOISE=1 bin/trace | grep -i nodes | tail -1)
export PROCS=1
for n in main plain mcts careful hce rd10 rel512c wide lc0kb64 own60kb64 noise gap; do s=$(date +%s); nice -n 19 python3 run.py $n 12 2>&1 | tail -3; echo $n $(wc -l < out/$n.txt) $(($(date +%s)-s))s; done
echo READY
