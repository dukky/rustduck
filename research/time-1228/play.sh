#!/bin/bash
cd ~/tm1228/g; rm -f ../done ../ob.state; echo PLAY > state; ln -sf ~/obworker/src/Client/Books/UHO_Lichess_4852_v1.epd book.epd
~/fastchess -engine cmd=../rd name=tilt option.TmLateTilt=100 -engine cmd=../rd name=main option.TmLateTilt=0 \
  -each tc=10+0.1 option.Hash=64 option.Threads=1 proto=uci -openings file=book.epd format=epd order=random -srand 1228 \
  -rounds 20000 -games 2 -repeat -concurrency 5 -recover -ratinginterval 50 -pgnout file=games.pgn > fc.log 2>&1 < /dev/null &
F=$!
while [ $(date -u +%H%M) -lt 0422 ] && kill -0 $F; do sleep 15; done
kill -INT $F; sleep 20; kill -0 $F 2>/dev/null && kill $F
sudo systemctl start ob-worker; systemctl is-active ob-worker > ../ob.state; touch ../done
