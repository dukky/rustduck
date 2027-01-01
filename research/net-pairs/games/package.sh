#!/bin/bash
# commit-check: no training: builds and benches for 4,000 games of all pairs against its control (docs/net-pairs-2027-01-01.md), minutes on 2 threads
# package.sh COMMIT control|arm, on the desktop, in a folder of its own. Joins the net, builds the engine as OpenBench does (make EVALFILE=), benches it, and for the
# control shows that the slow form with rows of zeros plays as the ordinary engine; for the arm compares the engine with the trainer on 5,000 positions.
# It only reads the folders of the runs. Results: games.txt (name, commit, sha256 of the net file, its first 8 letters as OpenBench names it, bench).
W=$HOME/agent-runs/net-pairs-games; mkdir -p $W && cd $W || exit 1; export PATH=$HOME/.cargo/bin:$PATH CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=$W/tgt; N="nice -n 19 taskset -c 4-7"
die() { echo "FAILED: $*"; exit 1; }
[ -d src ] || git clone -q --depth 1 -b net-pairs-0101 https://github.com/dukky/rustduck.git src; cd src; git fetch -q --depth 1 origin "$1" && git checkout -q --detach "$1" || die checkout; git checkout -q -- net
E=$(git rev-parse HEAD); A="--rel full --rel-width 512 --rel-clip 127 --pawn-pairs near --pair-cols 64 --hot files --hot-side right"
case $2 in
  control) run=$HOME/agent-runs/pairs-files/run/pf-s2; name=pf-s2-zero; what="32 zero"; h=$(cat $run/net.bin $run/net.bin.rel | sha256sum | cut -c1-64);;
  arm) for d in net-pairs-hb/run/ap32h-s2 net-pairs/run/ap32-s2; do [ -s $HOME/agent-runs/$d/done.txt ] && run=$HOME/agent-runs/$d && break; done; [ -n "$run" ] || die "no arm is done"; name=$(basename $run); what=32; h=$(cat $run/net.bin $run/net.bin.rel $run/net.bin.ap | sha256sum | cut -c1-64);;
  *) die "control or arm";; esac
[ "$h" = "$(cat $run/done.txt)" ] || die "the net is not the one its run wrote"
# Only the net may differ between the sides.
[ $2 = control ] || [ "$(awk '$1 == "pf-s2-zero" { e = $2 } END { print e }' $W/games.txt)" = "$E" ] || die "the control was built from another commit"
build() { $N make EVALFILE=$1 EXE=$2 CARGO="cargo" > ../make.log 2>&1 || die "make: $(tail -3 ../make.log)"; }   # the Makefile copies from target/release
unset CARGO_TARGET_DIR; python3 -I research/net-pairs/join.py $run/net.bin ../$name.bin $what || die join
build $W/$name.bin $W/rd-$name; b=$($N $W/rd-$name bench | grep -oE '^[0-9]+ nodes' | tail -1 | cut -d' ' -f1); [ -n "$b" ] || die bench
if [ $2 = arm ]; then   # 16 bits: what the pairs' sums come to, and the bound of everything else on these columns (12,574 for the control; the kernels wrap beyond 32,767)
  gcc -O3 -march=native -o $W/sumcheck $W/sumcheck.c && $N $W/sumcheck $run/net.bin.ap $HOME/rustduck-data/val-g13.bin 32 || die "sums in 16 bits"
  python3 -I research/net-pairs/join.py $run/net.bin ../plain.bin 0 || die join; cp ../plain.bin net/nnue.bin; : > net/rel.bin
  b2=$(RUSTFLAGS="-C target-cpu=haswell" CARGO_TARGET_DIR=$W/tgt $N cargo test --release embedded_sums -- --nocapture 2>&1 | grep "no lane"); git checkout -q -- net; echo "BOUND: $b2"
  x=$(grep -oE '[0-9]+\)$' <<< "$b2" | tr -d ')'); [ -n "$x" ] && [ "$x" -le 22000 ] || die "bound of the other rows"
fi
if [ $2 = control ]; then
  python3 -I research/net-pairs/join.py $run/net.bin ../plain.bin 0; build $W/plain.bin $W/rd-plain; p=$($N $W/rd-plain bench | grep -oE '^[0-9]+ nodes' | tail -1 | cut -d' ' -f1)
  [ "$p" = "$b" ] && echo "SAME BENCH as the ordinary engine: $p" || die "zero form $b, ordinary engine $p"
else
  cp $W/$name.bin net/nnue.bin; : > net/rel.bin; RUSTDUCK_POINTS=$W/points.txt RUSTDUCK_POINTS_N=5000 RUSTDUCK_POINTS_ONE=1 RUSTFLAGS="-C target-cpu=native" $N cargo test --release net_points -- --ignored > ../points.log 2>&1 || die points; git checkout -q -- net
  cut -d'|' -f1 $W/points.txt | sed 's/ *$//' > $W/fens.txt
  CARGO_TARGET_DIR=$W/tgt $N cargo build --release --locked --manifest-path tools/nnue-trainer/Cargo.toml > ../trainer.log 2>&1 || die trainer
  $N $W/tgt/release/nnue-trainer fen-eval --net $run/net.bin --fens $W/fens.txt --head pairwise-skip --buckets 8 --king-buckets kb64-a $A --ap 32 > $W/theirs.txt 2>&1 || die fen-eval
  python3 - <<P || die "engine against trainer"
m=[float(l.split('|')[6]) for l in open('$W/points.txt')]; t=[float(l.rsplit('|',1)[1]) for l in open('$W/theirs.txt') if '|' in l]; assert len(m)==len(t)>=5000,(len(m),len(t))
d=[abs(a-b) for a,b in zip(m,t) if abs(a)<19990]; out=sum(abs(a-b)>0.501+3e-6*abs(a) for a,b in zip(m,t) if abs(a)<19990); print(f'AGREE with the trainer: {len(d)} positions, mean {sum(d)/len(d):.3f} cp, most {max(d):.3f}, beyond rounding {out}'); assert out==0
P
fi
s=$(sha256sum $W/$name.bin | cut -c1-64); echo "$name $E $s ${s:0:8} $b" | tr a-f a-f | tee -a $W/games.txt
