#!/bin/bash
# DESKTOP=user@host gather.sh WANTED desktop server...   packs the finished blocks on each machine, brings them to the desktop
# (~/rustduck-data/finish-1226) and writes hard.txt, finish.txt and count.txt for train.sh, both sides with the same number of positions.
# Takes at most WANTED positions (0 = all, up to the 111,374,446 of the hard side). Run it when the machines have no match.
set -euo pipefail
V=~/rustduck-data/vssh S=~/rustduck-data/dssh FULL=111374446; want=$1; shift; sum=0 i=0; [ "$want" = 0 ] && want=$FULL
O='$HOME/rustduck-data/finish-1226'
LOW='renice -n 19 $$ > /dev/null; ' TWO='taskset -cp 0-1 $$ > /dev/null; '   # lowest priority; two threads on the desktop
on() { local h=$1; shift; if [ "$h" = desktop ]; then DSSH_TIMEOUT=3000 $S "$LOW$TWO$1"; else $V "$h" "$LOW$1" < /dev/null; fi; }
$S "mkdir -p $O"'; [ $(df --output=avail -BG / | tail -1 | tr -dc 0-9) -ge 26 ]' || { echo "desktop: too little space"; exit 1; }
for h in "$@"; do
  left=$((want - sum)); [ "$left" -gt 0 ] || break
  n=$(on "$h" "cd ~/datafinish/s2225/done && { ls *.gz | sort -n | xargs cat | gunzip; } | awk 'NR <= $left {print; n++} END {print n > \"../count\"}' | nice ~/datafinish/packer pack ../all.rfp - > ../pack.log 2>&1; grep -q '0 unparsed lines, 0 invalid' ../pack.log && cat ../count" | tr -d ' ')
  [ -n "$n" ] || { echo "$h: packing failed"; exit 1; }
  k=$((++i))
  if [ "$h" = desktop ]; then $S "mv ~/datafinish/s2225/all.rfp $O/part$k.rfp"
  else
    t=$(mktemp); $V "$h" 'cat ~/datafinish/s2225/all.rfp' < /dev/null > "$t"
    $S true && scp -q -o BatchMode=yes -o ConnectTimeout=10 "$t" "${DESKTOP:?user@host of the desktop}:rustduck-data/finish-1226/part$k.rfp" < /dev/null
    a=$(shasum -a 256 < "$t"); b=$($S "sha256sum < $O/part$k.rfp"); rm -f "$t"
    c=$($V "$h" 'sha256sum < ~/datafinish/s2225/all.rfp; rm ~/datafinish/s2225/all.rfp' < /dev/null)
    [ "$a" = "$b" ] && [ "$b" = "$c" ] || { echo "$h: copy differs"; exit 1; }
  fi
  sum=$((sum + n)); echo "part$k from $h: $n positions, total $sum"
done
# the hard side: whole files in name order, the last one cut (the stats files give each file's count)
DSSH_TIMEOUT=3000 $S "$LOW$TWO""set -e; O=$O; P=~/datafinish/packer; left=$sum; : > \$O/hard.txt
for f in ~/rustduck-data/vps/900001-20dec/*.rfp; do
  [ \$left -gt 0 ] || break
  n=\$(grep -oE '[0-9]+ positions gz' \${f%.rfp}.stats | cut -d' ' -f1)
  if [ \$n -le \$left ]; then echo \$f >> \$O/hard.txt; left=\$((left - n))
  else \$P unpack \$f \$O/t.bin > /dev/null 2>&1; [ \$(stat -c %s \$O/t.bin) = \$((n * 32)) ]; head -c \$((left * 32)) \$O/t.bin > \$O/u.bin; \$P pack \$O/hard-cut.rfp \$O/u.bin 2>&1 | grep -oE '[0-9]+ positions'
    rm \$O/t.bin \$O/u.bin; echo \$O/hard-cut.rfp >> \$O/hard.txt; left=0; fi
done
[ \$left = 0 ]; ls \$O/part*.rfp > \$O/finish.txt; echo $sum > \$O/count.txt; cp \$O/hard.txt \$O/finish.txt \$O/count.txt ~/agent-runs/data-finish/
wc -l \$O/hard.txt \$O/finish.txt; cat \$O/count.txt; df -h / | tail -1"
