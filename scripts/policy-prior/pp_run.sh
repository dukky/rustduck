#!/bin/bash
# pp_run.sh <tag> <depth> <ttdepth> <first> <count> <arms...>  : two shards, resumable
cd ~/agents/policy-prior; tag=$1 d=$2 t=$3 a=$4 n=$5; shift 5; arms="$*"; mkdir -p out
for s in 0 1; do (
 for ((c=a;c<a+n;c+=100)); do
  [ -s out/$tag-$c-$s ] && continue
  tail -n +$((c+1)) pos.txt | head -100 | awk "NR%2==$s" | while read -r f; do echo "ppolicy $d $t $arms | position fen $f"; done > out/in-$tag-$s
  echo quit >> out/in-$tag-$s
  ~/agents/slot.sh ${BIN:-target/release/rustduck} < out/in-$tag-$s > out/tmp-$tag-$s && mv out/tmp-$tag-$s out/$tag-$c-$s
 done ) & done; wait; echo done > out/$tag.done
