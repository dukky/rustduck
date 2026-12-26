#!/bin/bash
# after.sh ARM "INPUT FLAGS": a trained arm's losses (they decide nothing), then the games engine against the trainer and its bench. At most two threads.
cd ~/agent-runs/net-inputs || exit 1
a=$1; o=run/$a/net.bin; D=~/rustduck-data; say() { echo "$(date -u +%FT%TZ) $*" | tee -a run.log; }
l=; for v in val-g13:$D/val-g13.bin val-g19:$D/val-g19.bin val-t80-mar:$D/t80/val-t80-mar.bin; do
  l="$l ${v%%:*}=$(bin/nnue-trainer eval --net $o --val ${v#*:} --buckets 8 --king-buckets kb64-a --threads 2 $2 2>/dev/null | grep -oE 'loss [0-9.]+' | tail -1 | cut -c6-)"; done
say "LOSSES $a$l (a-s1 0.018630 0.019256 0.023696)"
bash engchk.sh $o "$2" $a; tail -1 run.log
