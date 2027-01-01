#!/bin/bash
# agree.sh DIR, from the repository root: the embedded net with rows for the facts of files, of zeros and random (nothing trained; DIR holds NAME.joined.bin, NAME.rel and trainer.bin):
# engine against trainer on 2,000 positions, and the engine's tests of updates with the random rows. The committed net files come back however this ends.
set -e; D=$1; T=${CARGO_TARGET_DIR:?}
(cd tools/nnue-trainer && cargo build --release -q 2>/dev/null)
cp net/nnue.bin .net-committed.bin; cp net/rel.bin .rel-committed.bin
trap 'mv -f .net-committed.bin net/nnue.bin; mv -f .rel-committed.bin net/rel.bin' EXIT
: > net/rel.bin
for n in zero random; do
  cp "$D/$n.joined.bin" net/nnue.bin; cp "$D/$n.rel" "$D/trainer.bin.rel"
  cargo test --release agreement -- --ignored --nocapture 2> "$D/err.txt" | grep -o 'EVAL .*' | sed 's/^EVAL //' > "$D/$n.engine"
  sed 's/ *|[^|]*$//' "$D/$n.engine" > "$D/fens.txt"
  "$T/release/nnue-trainer" fen-eval --net "$D/trainer.bin" --fens "$D/fens.txt" --head pairwise-skip --buckets 8 --king-buckets kb64-a --rel full --rel-width 512 --hot files | grep '|' > "$D/$n.trainer"
  paste -d'|' "$D/$n.engine" "$D/$n.trainer" | awk -F'|' -v n=$n '{d=$2-$NF; if(d<0)d=-d; if($2<19990 && $2>-19990){s+=d; c++; if(d>m)m=d}} END {printf "%s rows: engine against trainer, %d positions, mean %.3f cp, most %.3f\n", n, c, s/c, m}'
  cargo test --release -- --test-threads 2 rel:: nnue:: 2>/dev/null | grep -E "definition|lanes|FAILED|test result: .* [1-9][0-9]* passed"
  echo "bench 13" | (cargo run --release -q 2>/dev/null) | grep "Nodes searched"
done
paste -d'|' "$D/zero.engine" "$D/random.engine" | awk -F'|' '{d=$2-$4; s+=d<0?-d:d} END {printf "the random rows move the evaluation by %.0f cp on average\n", s/NR}'
