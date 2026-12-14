#!/usr/bin/env bash
# Interleaved speed comparison of two rustduck binaries that must search
# identically (e.g. a plain and a PGO build):
#
#   scripts/pgo-compare.sh <base> <candidate> [rounds] [bench-depth] [datagen-games] [datagen-threads]
#
# Requires default and depth-15 bench identity, both eval hashes and counts,
# and identical nodes on every timed run. Then alternates the run
# order every round (the fanless M3 and shared CI runners drift) and prints
# bench NPS and datagen games/s per round plus the mean gain of candidate over
# base. datagen-games=0 skips datagen.
set -euo pipefail
A=$1; B=$2; R=${3:-7}; D=${4:-13}; G=${5:-100}; T=${6:-1}
[[ $R =~ ^[1-9][0-9]*$ && $D =~ ^[1-9][0-9]*$ ]] || { echo "Expected positive rounds and depth" >&2; exit 1; }

signature() {
  printf 'bench\nbench 15\nevalhash\nquit\n' | "$1" | awk -F' *: *' '
    $1=="Nodes searched" { nodes[++n]=$2 }
    $1=="Evals hashed" { hc=$2; c++ }
    $1=="Eval hash" { h=$2; i++ }
    $1=="NNUE evals" { nc=$2; j++ }
    $1=="NNUE eval hash" { nn=$2; k++ }
    function count_ok(x) { return x ~ /^[1-9][0-9]*$/ }
    function hash_ok(x) { return length(x)==16 && x ~ /^[0-9a-fA-F]+$/ }
    END {
      if (n!=2 || !count_ok(nodes[1]) || !count_ok(nodes[2]) ||
          c!=1 || i!=1 || j!=1 || k!=1 || !count_ok(hc) || !count_ok(nc) ||
          hc!=nc || !hash_ok(h) || !hash_ok(nn)) {
        print "Missing or invalid bench/evalhash evidence" > "/dev/stderr"; exit 1
      }
      print nodes[1], nodes[2], hc, h, nc, nn
    }'
}
sa=$(signature "$A"); sb=$(signature "$B")
echo "base: $sa"
echo "cand: $sb"
if [ "$sa" != "$sb" ]; then echo "MISMATCH: bench or evaluation signature differs"; exit 1; fi
echo "identical: yes"

nps() {
  printf 'bench %s\nquit\n' "$D" | "$1" | awk -F' *: *' '
    $1=="Nodes searched" { nodes=$2; n++ }
    $1=="Nodes/second" { rate=$2; r++ }
    END {
      if (n!=1 || r!=1 || nodes !~ /^[1-9][0-9]*$/ || rate !~ /^[1-9][0-9]*$/) exit 1
      print nodes, rate
    }'
}
gps() { echo "datagen $TMP/dg.txt $G 5000 $T 3 0" | "$1" 2>&1 | sed -n 's/^datagen done.* \([0-9.]*\) games\/s.*/\1/p'; }
summary() { awk -v what="$1" -v expected="$2" '{print; sa+=$4; sb+=$6; n++} END {if(n!=expected || sa<=0 || sb<=0) exit 1; printf "%s mean: base %.2f candidate %.2f gain %+.2f%%\n", what, sa/n, sb/n, (sb/sa-1)*100}'; }

for i in $(seq 1 "$R"); do
  if [ $((i % 2)) = 1 ]; then a=$(nps "$A"); b=$(nps "$B"); else b=$(nps "$B"); a=$(nps "$A"); fi
  if [ "$i" = 1 ]; then expected_nodes=${a%% *}; fi
  if [[ ${a%% *} != "$expected_nodes" || ${b%% *} != "$expected_nodes" ]]; then
    echo "MISMATCH: bench $D nodes changed in round $i" >&2
    exit 1
  fi
  echo "nps $i base ${a#* } candidate ${b#* }"
done | summary "bench $D NPS" "$R"

if [ "$G" -gt 0 ]; then
  TMP=$(mktemp -d)
  trap 'unlink "$TMP/dg.txt" 2>/dev/null || true; rmdir "$TMP"' EXIT
  for i in $(seq 1 $(( (R + 1) / 2 ))); do
    if [ $((i % 2)) = 1 ]; then a=$(gps "$A"); b=$(gps "$B"); else b=$(gps "$B"); a=$(gps "$A"); fi
    echo "datagen $i base $a candidate $b"
  done | summary "datagen ${G}g x${T}t games/s" "$(( (R + 1) / 2 ))"
fi
