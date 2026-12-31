#!/bin/bash
# Data on the free server: games, logs in eight parts, positions for the policy. Everything in ~/bb.
cd ~/bb; mkdir -p log
[ -e games2.done ] || { printf "datagen games2.txt 16000 5000 8 1231099 0\nquit\n" | ./rdc3 > /dev/null 2> dg2.log && touch games2.done; }
for i in 0 1 2 3 4 5 6 7; do
  a=$((i * 1500)); [ -e log/n$a.done ] || (python3 cmds.py games2.txt log/n$a.bin $a 1500 100000 | ./rdc3 | tail -1 && touch log/n$a.done) &
done; wait
python3 - <<'P'
import random
r = random.Random(4); f = [l.split("|")[0].strip() for l in open("games2.txt") if l.count("|") == 2 and len(l.split("|")[0].split()) == 6]
r.shuffle(f)
for i in range(8): open("pol%d.fen" % i, "w").write("\n".join(f[i * 15000:(i + 1) * 15000]) + "\n")
P
for i in 0 1 2 3 4 5 6 7; do [ -e log/p$i.done ] || (printf "bitlog log/p$i.bin $((i * 20000))\npolicyf pol$i.fen 2000\nquit\n" | ./rdc3 > /dev/null && touch log/p$i.done) & done; wait
touch night1.done
