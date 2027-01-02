#!/bin/bash
# next400.sh: on nuremberg, in ~/tabletree. `next400.sh short`: both nets with 1 million positions, judged like the long ones. Without a word: waits until the memory study
# (speed8.sh, which goes on as mem2.sh; mcts_uci) and every trainer have been gone for three minutes (at most 12 hours), stops the OpenBench worker once, trains the base and
# lanes128x3h at 512 columns on 400 million positions, writes the table and the bar into verdict400.txt; the worker is started again however this ends. Log: next400.log
cd ~/tabletree || exit 1
A="base+h512+s8 lanes128x3h+h512+s8"
say() { echo "$(date -u +%FT%TZ) $*" >> next400.log; }
judge() { M=$1 python3 table.py "$(cat REV)-train3" $A > "$2" 2>&1 || echo "FAILED: table" >> "$2"; python3 bar.py "$2" >> "$2" 2>&1; }
if [ "$1" = short ]; then T=8 nice -5 python3 arms.py 1 1 $A 2>&1 | tail -5; judge 1 verdict-short.txt; cat verdict-short.txt; exit; fi
exec 9> run.lock; flock -n 9 || { echo "already running"; exit 1; }
say waiting; free=0; n=0
while [ $free -lt 18 ]; do
  sleep 10; n=$((n+1)); [ $n -gt 4320 ] && { say "FAILED: not free after 12 hours"; echo "FAILED: never started" > verdict400.txt; exit 1; }
  if pgrep -x nnue-trainer > /dev/null || pgrep -f "nnue-traine[r]" > /dev/null || pgrep -f "mcts_uc[i]" > /dev/null || pgrep -f "^(/bin/)?bash (.*/)?(go|wrap|queue|long|mem2|speed8)\.sh" > /dev/null; then free=0; else free=$((free+1)); fi
done
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 3
say "400 million: $A"; T=8 setsid python3 arms.py 1 400 $A >> arms.log 2>&1 9>&- & P=$!; wait $P; r=$?; P=; say "ended $r"; [ $r = 0 ] || say FAILED
judge 400 verdict400.txt; say "ALL DONE: $(tail -1 verdict400.txt)"
