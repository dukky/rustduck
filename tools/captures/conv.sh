#!/bin/bash
# conv.sh: desktop. Only the positions our filter drops for the kind of move, from the same months and data set as t80-2024-04..06; streamed, nothing kept but .rfp
set -o pipefail; cd ~/agent-runs/captures; O=/mnt/e/rd-captures; mkdir -p $O; N="nice -n 10 taskset -c 4-7"; T=~/agent-runs/net-data/bin/nnue-trainer
B=https://huggingface.co/datasets/linrock
say() { echo "$(date -u +%FT%TZ) $*" >> conv.log; }
# held-out: December 2023, in neither the control nor this net
if [ ! -s heldout-quiet.bin ]; then
  curl -sfL -r 0-59999999 $B/test80-2023/resolve/main/test80-2023-12-dec-2tb7p.min-v2.binpack.zst | ~/agent-runs/t80/bin/zstd -dc 2>/dev/null > dec.binpack
  $N bin/binpack binpack dec.binpack dc.bin --only-captures > dec-c.log 2>&1; $N bin/binpack binpack dec.binpack dq.bin > dec-q.log 2>&1
  python3 -c '
import numpy as np
for a,b in (("dc","captures"),("dq","quiet")):
    x=np.fromfile(a+".bin",dtype="V32"); k=len(x)//1000000; x[::k][:1000000].tofile("heldout-"+b+".bin"); print(b,len(x),k)' >> conv.log
  rm -f dec.binpack dc.bin dq.bin; say "held-out built"
fi
for m in 05-may 06-jun 04-apr; do (
  o=$O/cap-2024-$m.rfp; [ -s $o ] && exit; f=fifo-$m.bin; rm -f $f; mkfifo $f; say "start $m"
  { curl -sfL --retry 5 "$B/test80-2024/resolve/main/test80-2024-$m-2tb7p.min-v2.binpack.zst" | ~/agent-runs/t80/bin/zstd -dc | $N bin/binpack binpack - $f --only-captures; echo "codes ${PIPESTATUS[*]}"; } > conv-$m.log 2>&1 &
  $N $T pack $o.part $f > pack-$m.log 2>&1; r=$?; wait; rm -f $f
  if [ $r = 0 ] && grep -q "codes 0 0 0" conv-$m.log && ! grep -q truncated conv-$m.log; then mv $o.part $o; say "done $m $(tail -1 pack-$m.log | cut -c1-150)"; else say "FAILED $m"; fi ) & done; wait
[ "$(ls $O/cap-2024-*.rfp | wc -l)" = 3 ] && { sha256sum $O/*.rfp > cap.sha; say CONV_ALL_DONE; } || say CONV_FAILED
