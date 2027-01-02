#!/bin/bash
# commit-check: no training: agree.sh NET JOINED SWITCHES: the engine (built by build.sh for nets of this shape) with the joined file against the trainer's fen-eval, 2,000 positions of random games. Fails beyond 0.55 cp (half a centipawn is the engine's rounding).
cd ~/agent-runs/piece-narrow || exit 1; w=$(mktemp -d chk/agree.XXXXXX) || exit 1; c=0; net=$1 joined=$2; shift 2
N="nice -n 19 taskset -c 4-7"
for cpu in native haswell; do
  off=X=1; [ $cpu = haswell ] && off=RUSTDUCK_NO_AVX512=1
  env "$off" PAIRS_NET="$joined" $N bin16/engine-tests-$cpu rel::pairs::tests::agreement --ignored --nocapture --exact > $w/engine.txt 2>&1 || c=1
  sed -n 's/^.*EVAL \(.*\) | .*$/\1/p' $w/engine.txt > $w/fens.txt
  $N bin16/nnue-trainer fen-eval --net "$net" --fens $w/fens.txt --head pairwise-skip --buckets 8 --king-buckets kb64-a --rel full --rel-width 512 "$@" > $w/trainer.txt 2>&1 || c=1
  python3 -I agree.py $w $cpu || c=1
done
rm -f $w/engine.txt $w/fens.txt $w/trainer.txt; rmdir $w; exit $c
