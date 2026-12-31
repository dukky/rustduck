#!/bin/bash
# gen.sh SET THREADS FIRST LAST: chunks FIRST..LAST of a set (learn: 1,000 games, cheap; main: 250 games, deep), skipping finished ones; stops at a file STOP
cd ~/futures; mkdir -p parts
for c in $(seq $3 $4); do
  [ -e STOP ] && exit; f=parts/$1$c; [ -e $f.done ] && continue; mkdir $f.lock 2> /dev/null || continue
  if [ $1 = learn ]; then a="1000 $2 1231001 $((c * 1000)) 12 cheap"; else a="250 $2 1231002 $((c * 250)) 4 deep"; fi
  for e in rec x fen; do [ -e $f.$e ] && unlink $f.$e; done
  if echo "futures $f $a" | nice -n 19 ./fut > $f.log 2>&1 && grep -q ^done $f.log; then touch $f.done; fi; rmdir $f.lock
done
