#!/bin/bash
# ship.sh ARM: laptop. Takes a finished arm of run.sh from the training machine to the OpenBench server's home folder and
# prints what its match needs. It uploads nothing to OpenBench and submits nothing: `match.py ARM` on the server does both.
set -euo pipefail
a=$1; X=$HOME/rustduck-data; D='~/agent-runs/net-inputs'
line=$("$X/dssh" "grep -E ' ENGINE $a OK ' $D/run.log | tail -1"); echo "$line"
case $line in *" bench="*) ;; *) echo "no finished engine step for $a"; exit 1 ;; esac
h=$(echo "$line" | grep -oE 'sha256=[0-9a-f]{64}' | cut -c8-)
e=$(echo "$line" | grep -oE 'engine=[0-9a-f]{40}' | cut -c8-)
b=$(echo "$line" | grep -oE 'bench=[0-9]+' | cut -c7-)
"$X/dssh" "cat $D/run/$a/net.bin \$(ls $D/run/$a/net.bin.rel $D/run/$a/net.bin.thr 2>/dev/null)" | "$X/vssh" london "mkdir -p ~/net-inputs; cat > ~/net-inputs/$a.part"
[ "$("$X/vssh" london "sha256sum < ~/net-inputs/$a.part" | cut -c1-64)" = "$h" ] || { echo "damaged copy"; exit 1; }
"$X/vssh" london "cd ~/net-inputs; mv $a.part $a.bin; echo '{\"sha256\": \"$h\", \"bench\": \"$b\", \"engine\": \"$e\"}' > $a.json"
echo "on the server: ~/net-inputs/$a.bin, network $(echo "${h:0:8}" | tr a-f A-F), bench $b"
