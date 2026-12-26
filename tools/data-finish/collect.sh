#!/bin/bash
# Self-play in blocks of 1,000 games (about 2 minutes), stoppable at any moment.
#   collect.sh DIR PROGRAM SEED FIRST_GAME BLOCKS THREADS SOFTNODES HARDCAP [behind]
# A finished block is DIR/done/<first game>.txt.gz plus a line in DIR/blocks.txt. Finished blocks are skipped on a restart;
# a killed block is played again with the same games. Stop: touch DIR/STOP (after this block) or kill this script (at once).
# "behind": only work while the OpenBench worker on this machine has had no child process for 90 seconds
# (it asks for work every 60); the block is killed within about a second when the worker starts anything.
set -u
D=$1 P=$2 SEED=$3 FIRST=$4 N=$5 T=$6 SOFT=$7 CAP=$8 MODE=${9:-alone}; G=${GAMES:-1000}; MINFREE=${MINFREE:-15}
mkdir -p "$D/done" && cd "$D" || exit 1
exec 9> lock; command -v flock > /dev/null && { flock -n 9 || { echo "already running in $D"; exit 1; }; }
say() { echo "$(date -u +%FT%TZ) $*" >> collect.log; }
CH=; stop() { [ -n "$CH" ] && kill "$CH" 2> /dev/null; rm -f part.*; say "stopped by signal"; exit 0; }
trap stop TERM INT HUP
worker_busy() {
  local w; w=$(pgrep -f '^[^ ]*[Pp]ython[0-9.]*( -u)? client\.py -S') || return 0   # worker not found: never play
  local x; for x in $w; do pgrep -P "$x" > /dev/null && return 0; done; return 1
}
wait_idle() { local n=0; while [ $n -lt "${IDLE:-90}" ]; do [ -e STOP ] && return; if worker_busy; then n=0; sleep 5; else n=$((n + 1)); sleep 1; fi; done; }
say "start: seed $SEED from game $FIRST, $N blocks of $G, $T threads, softnodes $SOFT, cap $CAP, $MODE, program $( (sha256sum "$P" || shasum -a 256 "$P") 2> /dev/null | cut -c1-16)"
opt=; [ "$SOFT" != 0 ] && opt="softnodes=$SOFT"; idle=0
for ((i = 0; i < N; i++)); do
  f=$((FIRST + i * G)); [ -s "done/$f.txt.gz" ] && continue
  while :; do
    [ -e STOP ] && { say "STOP file"; exit 0; }
    [ "$(df -Pk . | awk 'NR==2 {print int($4 / 1048576)}')" -ge "$MINFREE" ] || { say "less than $MINFREE GB free: ending"; exit 1; }
    [ "$MODE" = behind ] && [ $idle = 0 ] && { wait_idle; idle=1; continue; }
    printf 'datagen part.txt %s %s %s %s %s %s\nquit\n' "$G" "$CAP" "$T" "$SEED" "$f" "$opt" > part.cmd
    nice -n 10 "$P" < part.cmd > /dev/null 2> part.log 9>&- & CH=$!
    hit=0
    while kill -0 $CH 2> /dev/null; do
      if [ "$MODE" = behind ] && worker_busy; then kill -9 $CH; hit=1; fi
      sleep 1 & wait $!
    done
    wait $CH; rc=$?; CH=
    [ $hit = 1 ] && { rm -f part.*; say "gave way to the worker, block $f later"; idle=0; continue; }
    break
  done
  line=$(grep '^datagen done' part.log); n=$(sed -n 's/.* positions \([0-9]*\) .*/\1/p' <<< "$line")
  good=$(grep -cE '^[1-8pnbrqkPNBRQK/]+ [wb] (-|[KQkq]+) (-|[a-h][36]) [0-9]+ [0-9]+ \| -?[0-9]+ \| (1\.0|0\.5|0\.0)$' part.txt)
  { [ "$rc" = 0 ] && [ -n "$n" ] && [ "$n" = "$good" ]; } || { say "block $f BAD: code $rc, $n positions, $good legal lines: ending"; mv part.txt bad-$f.txt; exit 1; }
  gzip -6 < part.txt > part.gz && mv part.gz "done/$f.txt.gz" && echo "$f $line" >> blocks.txt
  rm -f part.*
done
say "all blocks done"
