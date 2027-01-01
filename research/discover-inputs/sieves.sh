#!/bin/bash
# sieves.sh NAME... : the sieve on a named net; output sieve/NAME.bin and .txt
cd ~/disc; mkdir -p sieve; T=${DT:-target/release/nnue-trainer}
R="--rel full --rel-width 64 --rel-clip 127"; W="--rel full --rel-width 512 --rel-clip 127"
S="--head pairwise-skip --buckets 8 --data data/train --stride ${STRIDE:-8} --positions ${POS:-24000000}"
pst="--net nets/pst.bin --king-buckets kb8m"; rel="--net nets/base.bin --king-buckets kb8m $R"; prs="--net nets/pairs.bin --king-buckets kb8m $R --pawn-pairs near"
wr="--net nets/wide-ctl.bin --king-buckets kb64-a $W"; wp="--net nets/wide-pairs.bin --king-buckets kb64-a $W --pawn-pairs near"
F="--skip-chunks 3400"  # the chunks that no earlier sieve has used
for n in "$@"; do
  case $n in
    pst) a="$pst";; rel) a="$rel";; pairs) a="$prs";; wide) a="$wr";; widepairs) a="$wp";;
    pst-shuf) a="$pst --shuffled --hot-donor data/donor.bin";; rel-shuf) a="$rel --shuffled --hot-donor data/donor.bin";;
    pst-plant) a="$pst --plant-at 1,2,3,1,0.05";; pst-plant3) a="$pst --plant-at 1,2,3,1,0.15";;
    fresh-pst) a="$pst $F";; fresh-pairs) a="$prs $F";; fresh-rel) a="$rel $F";; fresh-xray) a="--net nets/xray.bin --king-buckets kb8m $R --xray $F";;
    plants-pst) a="$pst $F --plant-at $(cat plants.txt)";; plants-pairs) a="$prs $F --plant-at $(cat plants.txt)";;
    pairs-ctrl) a="$prs --space 2";; widepairs-ctrl) a="$wp --space 2";; *) echo "no $n"; continue;;
  esac
  nice $T sieve $S $a --out sieve/$n.bin > sieve/$n.txt 2>&1; echo "$n: $(tail -1 sieve/$n.txt)"
done
