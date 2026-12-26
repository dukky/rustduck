#!/bin/bash
# gather.sh WANTED server...   packs the finished blocks on each server, brings them to the desktop (~/rustduck-data/finish-1226)
# and writes hard.txt, finish.txt and count.txt for train.sh. Takes exactly WANTED positions (0 = all); the last server's file is cut.
# Run it when the machines have no match: packing uses one core for some minutes.
set -euo pipefail
V=~/rustduck-data/vssh S=~/rustduck-data/dssh; want=$1; shift; sum=0 i=0
$S 'mkdir -p ~/rustduck-data/finish-1226; [ $(df --output=avail -BG / | tail -1 | tr -dc 0-9) -ge 25 ]' || { echo "desktop: too little space"; exit 1; }
for h in "$@"; do
  left=$([ "$want" = 0 ] && echo 0 || echo $((want - sum))); [ "$want" != 0 ] && [ "$left" -le 0 ] && break
  n=$($V "$h" "cd ~/datafinish/s2225/done && { ls *.gz | sort -n | xargs cat | gunzip; } | { [ $left = 0 ] && cat || awk 'NR <= $left'; } | tee >(wc -l > ../count) | nice ~/datafinish/packer pack ../all.rfp - > ../pack.log 2>&1; sleep 1; grep -q '0 unparsed lines, 0 invalid' ../pack.log && cat ../count" < /dev/null | tr -d ' ')
  [ -n "$n" ] || { echo "$h: packing failed"; exit 1; }
  k=$((++i)); t=$(mktemp); $V "$h" 'cat ~/datafinish/s2225/all.rfp' < /dev/null > "$t"
  $S true && scp -q -o BatchMode=yes -o ConnectTimeout=10 "$t" "${DESKTOP:?user@host of the desktop}:rustduck-data/finish-1226/part$k.rfp" < /dev/null; rm -f "$t"
  a=$($V "$h" 'sha256sum < ~/datafinish/s2225/all.rfp' < /dev/null); b=$($S "sha256sum < ~/rustduck-data/finish-1226/part$k.rfp" < /dev/null)
  [ "$a" = "$b" ] || { echo "$h: copy differs"; exit 1; }
  sum=$((sum + n)); echo "part$k $n positions, total $sum"
done
[ "$sum" = 111374446 ] || { echo "not the full set: the hard side must be cut to $sum positions first; lists not written"; exit 1; }
$S "cd ~/agent-runs/data-finish && ls ~/rustduck-data/finish-1226/part*.rfp > finish.txt && ls ~/rustduck-data/vps/900001-20dec/*.rfp > hard.txt && echo $sum > count.txt; wc -l hard.txt finish.txt; cat count.txt" < /dev/null
