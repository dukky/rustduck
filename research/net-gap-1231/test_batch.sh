#!/bin/bash
# The marker of game.sh, tried on tiny batches: interrupted, played again, one result spoilt, a batch that overlaps another.
cd ~/netgap; mkdir -p tst && cd tst && ln -sfn ../eng eng; ln -sfn ../UHO.epd UHO.epd; for f in elo.py forms.py mul.json; do ln -sfn ../$f $f; done; sed 's#cd ~/netgap;#cd ~/netgap/tst;#' ../game.sh > game.sh; rm -rf games batches.log
setsid bash game.sh rd+self:1.0 8000 10 1 & p=$!; sleep 3; kill -INT -- -$p; sleep 2
echo "after the interruption: $(ls games)"; grep -c '^\[Result' games/*.pgn; cat batches.log; python3 elo.py
bash game.sh rd+self:1.0 8000 10 1; echo "after the retry: $(ls games)"; cat batches.log; python3 elo.py
sed -i '0,/^\[Result "[^"]*"\]/s//[Result "*"]/' games/*.pgn; echo "one result spoilt:"; python3 elo.py
bash game.sh rd+self:1.0 8000 10 5; echo "overlapping batch:"; python3 elo.py 2>&1 | cut -c1-120 | head -4
