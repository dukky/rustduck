#!/bin/bash
# window.sh CORES MINUTES: worker off, build, time, worker on again whatever happens. All cores at once, one engine alone, several threads.
# commit-check: best net size for Rustduck, asked for by the owner, short speed measurements
cd ~/netsize || exit 1; N=$1; B=~/netsize/bin; L=~/netsize/window.log; S=scripts/diag/netsize; export RAW=~/netsize/raw.jsonl
trap 'pkill -P $$; [ -n "$WAS" ] && sudo systemctl start ob-worker; echo "WORKER $(systemctl is-active ob-worker) $(date -u +%T)" >> $L; echo DONE >> $L' EXIT
systemctl is-active -q ob-worker && WAS=1
sudo systemctl stop ob-worker; sleep 3; echo "START $(date -u +%T)" >> $L
END=$((SECONDS + 60 * $2))
bash $S/build.sh $B 5 >> $L 2>&1; echo "BUILT $(date -u +%T)" >> $L
ab() { # rounds depth cores options arms...
  local r=$1 d=$2 c=$3 o=$4; shift 4; local a=(); for x in "$@"; do a+=("$x=$B/$x$o"); done
  local left=$((END - SECONDS)); [ $left -gt 60 ] || { echo "no time: $*" >> $L; return; }
  echo "== cores $c depth $d$o $(date -u +%T)" >> $L; timeout $left python3 $S/ab.py $r $S/g57.fen $d $c "${a[@]}" >> $L 2>&1; }
A="full copy w1280 w1536 w2048 r1024 h32 deep"
groups() { ab $1 $2 $3 "$4" $A; for g in "a768 w768" "a512 w512" "a256 r256" "a8 h8"; do ab $1 $2 $3 "$4" $g; done; }
groups ${R1:-3} ${D:-12} $(seq -s, 0 $((N - 1))) ""
groups ${R2:-4} ${D:-12} 2 ""
T=${T:-4}; for g in "full copy w1280 w1536 w2048 r1024" "a768 w768" "a512 w512"; do ab ${R3:-5} ${D3:-14} 0-$((N - 1)) ",Threads=$T" $g; done
