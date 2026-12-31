#!/bin/bash
# game.sh ARM NODES ROUNDS START: our search with another evaluation (or a mode of it) against today's engine; both colours, games/ARM@NODES-START.pgn
# ARM: engine[+mode], e.g. triumviratus-9.0, triumviratus-9.0+in:mid, rd+self:1.1; bin:NEW:OLD plays two of our own programs.
[ -z "$Q" ] && [ -s ~/netgap/queue.txt ] && exec bash ~/netgap/run6.sh  # the large server went over to a queue while run2.sh was playing
cd ~/netgap; a=$1; n=$2; r=$3; s=$4; mkdir -p games wrap; B=eng/plain; W=wrap/$a
o=games/$a@$n-$s; [ -s "$o.done" ] && exit 0  # so an interrupted batch is played again from its start
case $a in
bin:*) IFS=: read -r _ x y <<< "$a"; W=eng/$x; B=eng/$y ;;
rd+self:*) printf '#!/bin/sh\nexport RD_EXT_MODE=self RD_EXT_MUL=%s\nexec "%s"\n' "${a#rd+self:}" "$PWD/eng/rd" > "$W" ;;
*) e=${a%%+*}; m=all; [ "$a" = "$e" ] || m=${a#*+}
  python3 - "$e" "$m" "$PWD" > "$W" <<'P'
import json, sys, shlex
from os import environ
e, m, d = sys.argv[1:4]; sys.path.insert(0, d)
from forms import FORM
k, v, z = FORM[e]; mul = json.load(open(d + "/mul.json"))[e]
if e.startswith(("coda", "stockfish-18")): mul *= 100
print("#!/bin/sh\nexport " + " ".join(f"{a}={shlex.quote(str(b))}" for a, b in dict(RD_EXT_EVAL=f"{d}/eng/{e}", RD_EXT_MUL=mul, RD_EXT_KEY=k, RD_EXT_END=z, RD_EXT_VIEW=v, RD_EXT_MODE=m).items()) + f"\nexec {d}/eng/rd")
P
esac
chmod +x "$W"
rm -f "$o.done"
${FC:-$HOME/fastchess} -engine name=arm cmd="./$W" -engine name=main cmd="./$B" -each proto=uci tc=inf nodes=$n option.Hash=64 option.Threads=1 \
 -openings file=UHO.epd format=epd order=random start=$s -srand 1231 -rounds $r -games 2 -repeat -concurrency $(nproc) -recover -ratinginterval 0 \
 -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -pgnout file="$o.pgn" append=false > "$o.log" 2>&1
rc=$?; echo "$(date -u +%T) $o code $rc, $(grep -cE 'disconnect|stall|illegal|loses on time' "$o.log") abnormal endings" >> batches.log
# finished only if fastchess ended well and every opening was played to a result with both colours
[ $rc = 0 ] && python3 elo.py --check "$o.pgn" "$r" >> batches.log && echo "$r" > "$o.done"
