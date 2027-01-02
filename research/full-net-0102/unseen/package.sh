#!/bin/bash
# commit-check: no training: builds main with each arm's net as an OpenBench worker does, for the benches of the 4,000 games; minutes on 2 threads
# package.sh COMMIT   after both arms; prints one line a net: name, commit, checksum, bench
cd ~/agent-runs/unseen-0102 || exit 1; export PATH=$HOME/.cargo/bin:$PATH CARGO_BUILD_JOBS=2; N="nice -n 19 taskset -c 4-7"
[ -d engine ] || git clone -q https://github.com/dukky/rustduck.git engine; (cd engine && git fetch -q && git checkout -q --detach "$1") || { echo "FAILED: checkout"; exit 1; }
for a in old new; do
  [ -s run/$a/done.txt ] || { echo "FAILED: arm $a is not done"; exit 1; }
  (cd engine && $N make -s EVALFILE=$HOME/agent-runs/unseen-0102/run/$a/joined.bin EXE=$HOME/agent-runs/unseen-0102/rd-$a) > make-$a.log 2>&1 || { echo "FAILED: make $a: $(tail -2 make-$a.log)"; exit 1; }
  echo "unseen-$a $(git -C engine rev-parse HEAD) $(sha256sum run/$a/joined.bin | cut -c1-8 | tr a-f A-F) $(echo bench | $N ./rd-$a 2>&1 | tail -1 | cut -d' ' -f1)" | tee -a games.txt
done
