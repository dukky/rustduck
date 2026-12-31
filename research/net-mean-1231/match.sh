#!/bin/bash
# match.sh: today's net and rel512c half and half in every static value, against main 6f4805ab. The settings, book and
# openings (1 to 1,000 of the same shuffle, both colours) of P35 (research/mcts-lessons-1230/games.sh).
# Start: cd ~/netmean; setsid nohup nice -n 19 ./match.sh > match.out 2>&1 < /dev/null &
# Eight engines take 2.7 GB, up to 1 GB each while the second net loads: not beside an OpenBench worker with eight more.
# Bar, fixed before any game: +20 or more, lower end of the 95% interval +11 or more; below: closed.
set -e; cd ~/netmean; N=M50
sha256sum -c --quiet match.sha256
[ $(awk '/MemAvailable/{print int($2/1024)}' /proc/meminfo) -ge 5000 ] || { echo "less than 5 GB free: is the OpenBench worker running?"; exit 1; }
[ -e games/$N.pgn ] && { echo "games/$N.pgn is there already"; exit 1; }; mkdir -p games
~/fastchess -engine name=$N cmd=./bin/mean option.MixFile=$PWD/nets/rel512c.bin option.Mix=50 option.MixScale=1018 -engine name=main cmd=./bin/main \
 -each proto=uci tc=inf nodes=25000 option.Hash=16 option.Threads=1 \
 -openings file=$HOME/obworker/src/Client/Books/UHO_Lichess_4852_v1.epd format=epd order=random start=1 -srand 1230 -rounds 1000 -games 2 -repeat -concurrency 4 -recover \
 -ratinginterval 200 -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -pgnout file=games/$N.pgn append=false > games/$N.log 2>&1
grep -E "^Elo|^Games|^Ptnml" games/$N.log | tail -3
python3 score.py games/$N.pgn $N
