#!/bin/bash
# commit-check: no training: one engine build and 5,000 evaluations, minutes on one core
# agree.sh NET COMMIT: the engine (branch pawn-pairs-engine-0102 at COMMIT) with the trainer's net NET and NET.rel embedded, against the trainer on 5,000
# positions; the sums must fit 16 bits. The trainer is asked without --rel-shared: the file must need no switch.
set -e; cd ~/agent-runs/rel-shared; net=$(realpath $1); W=$PWD; export PATH=$HOME/.cargo/bin:$PATH CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR=$W/tgt-eng; N="nice -n 19 taskset -c 7"
mkdir -p eng; [ -d eng/src ] || git clone -q --depth 1 -b pawn-pairs-engine-0102 https://github.com/dukky/rustduck.git eng/src
cd eng/src; git fetch -q --depth 1 origin $2; git checkout -q -f --detach $2; git log --oneline -1
cat > ../join.py <<'P'
import sys; sys.path.insert(0, sys.argv[1] + "/scripts"); import net_pack
net, rows = net_pack.read_net(sys.argv[2]); open(sys.argv[3], "wb").write(net + net_pack.rows_to_engine(rows, net))
P
python3 -I ../join.py $W/eng/src $net ../joined.bin; ls -la ../joined.bin
cp ../joined.bin net/nnue.bin; : > net/rel.bin
RUSTDUCK_POINTS=$W/eng/points.txt RUSTDUCK_POINTS_N=5000 RUSTDUCK_POINTS_ONE=1 RUSTFLAGS="-C target-cpu=native" $N cargo test --release net_points -- --ignored > ../points.log 2>&1 || { tail -5 ../points.log; exit 1; }
RUSTFLAGS="-C target-cpu=native" $N cargo test --release embedded_sums -- --nocapture 2>&1 | grep -E "no lane|test result" | head -2
RUSTFLAGS="-C target-cpu=native" $N cargo build --release > ../build.log 2>&1; $N $W/tgt-eng/release/rustduck bench 2>/dev/null | grep -iE "nodes searched"
git checkout -q -f -- net; cut -d'|' -f1 ../points.txt | sed 's/ *$//' > ../fens.txt
cd $W; $N bin/nnue-trainer fen-eval --net $net --fens eng/fens.txt --head pairwise-skip --buckets 8 --king-buckets kb64-a --rel full --rel-width 512 --pawn-pairs near > eng/theirs.txt 2> eng/theirs.err
python3 -I - <<'P'
m=[float(l.split('|')[6]) for l in open('eng/points.txt')]; t=[float(l.rsplit('|',1)[1]) for l in open('eng/theirs.txt') if '|' in l]; assert len(m)==len(t)>=5000,(len(m),len(t))
d=[abs(a-b) for a,b in zip(m,t) if abs(a)<19990]; out=sum(x>0.501+3e-6*abs(a) for x,a in zip(d,[a for a in m if abs(a)<19990]))
print(f'ENGINE AGAINST TRAINER: {len(d)} positions, mean {sum(d)/len(d):.3f} cp, most {max(d):.3f}, beyond rounding {out}'); assert out==0
P
echo AGREE OK
