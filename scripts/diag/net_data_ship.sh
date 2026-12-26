#!/bin/bash
# net_data_ship.sh ARM: laptop. Takes a finished arm of net_data_run.sh from the training machine to the OpenBench server's home folder and
# prints what its match needs. It uploads nothing to OpenBench and submits nothing: `net_data_match.py ARM` on the server does both.
set -euo pipefail
a=$1; X=$HOME/rustduck-data; D='~/agent-runs/net-data'
line=$("$X/dssh" "grep -E ' ENGINE $a ' $D/run.log | tail -1"); echo "$line"
case $line in *" bench="*) ;; *) echo "no finished engine step for $a"; exit 1 ;; esac
h=$(echo "$line" | grep -oE 'sha256=[0-9a-f]{64}' | cut -c8-)
b=$(echo "$line" | grep -oE 'bench=[0-9]+' | cut -c7-)
"$X/dssh" "cat $D/run/$a/net.bin" | "$X/vssh" london "mkdir -p ~/net-data; cat > ~/net-data/$a.part"
[ "$("$X/vssh" london "sha256sum < ~/net-data/$a.part" | cut -c1-64)" = "$h" ] || { echo "damaged copy"; exit 1; }
"$X/vssh" london "cd ~/net-data; mv $a.part $a.bin; echo '{\"sha256\": \"$h\", \"bench\": \"$b\"}' > $a.json"
echo "on the server: ~/net-data/$a.bin, network $(echo "${h:0:8}" | tr a-f A-F), bench $b"
