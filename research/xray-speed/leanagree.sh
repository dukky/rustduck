# leanagree.sh SRC: engine against trainer with --xray-lean and random rows (also for the triples left out, which neither may use)
cd ~/agent-runs/xray-speed; export PATH=$HOME/.cargo/bin:$PATH; rm -rf tsrc/src; tar xzf $1.tgz -C tsrc 2>/dev/null; rm -rf tsrc/tools/nnue-trainer/src; tar xzf trainer.tgz -C tsrc 2>/dev/null
cd src; M="python3 -I scripts/diag/pawn-pairs/make_net.py"; $M ../nets/la.bin --set none --xray 40 --xray-lean; $M ../nets/lat.bin --set none --xray 40 --xray-lean --trainer; cd ../tsrc; cp ../nets/la.bin net/nnue.bin; : > net/rel.bin
head -2000 ~/agent-runs/net-expcont-headcheck/fens.txt | sed 's/|.*//' > /dev/shm/lf.txt; wc -l /dev/shm/lf.txt; head -1 /dev/shm/lf.txt
XRAY_NET=$PWD/../nets/la.bin XRAY_FENS=/dev/shm/lf.txt CARGO_TARGET_DIR=$PWD/../ttest RUSTFLAGS="-C target-cpu=native" cargo test --release --bin rustduck rel::xray::agreement -- --ignored --nocapture 2>/dev/null | grep '^EVAL' | sed 's/.*| *//' > /dev/shm/le.txt
(cd tools/nnue-trainer; CARGO_TARGET_DIR=$PWD/../../../ttr RUSTFLAGS="-C target-cpu=native" cargo build --release 2>&1 | grep -A8 ^error)
for l in "--xray --xray-lean" "--xray"; do ../ttr/release/nnue-trainer fen-eval --net ../nets/lat.bin --fens /dev/shm/lf.txt --head pairwise-skip --buckets 8 --king-buckets kb64-a --rel full --rel-width 512 $l | grep '|' | sed 's/.*| *//' > /dev/shm/lt.txt
paste /dev/shm/le.txt /dev/shm/lt.txt | awk -v l="$l" '{d=$1-$2; if(d<0)d=-d; s+=d; if(d>m)m=d; n++} END {print l, n, "positions: mean difference", s/n, "most", m}'; done
