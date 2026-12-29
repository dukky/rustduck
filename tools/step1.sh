cd ~/rules1228; while pgrep -x fastchess >/dev/null; do sleep 2; done
export BIN=$PWD/rd BK=$PWD/uho.epd FC=$PWD/fastchess
python3 score.py off5k.pgn >> step0.txt
S=1500
for s in 1 2; do python3 gp.py ev$s.log RuleNode RfpOff=1 evolve $s $S 5000 & python3 gp.py ra$s.log RuleNode RfpOff=1 random 10$s $S 5000 & done; wait
M=$(wc -l < ev1.log); python3 gp.py sh1.log RuleNode RfpOff=1 shuffle 7 60 5000 ev1.log:ev2.log $(tail -1 ev1.log | cut -d' ' -f5)
python3 pick.py 5000 RfpOff=1 RuleNode 5 ev1.log ev2.log ra1.log ra2.log sh1.log > pick1.txt
echo PICKED >> pick1.txt
python3 corr.py 5000 300 RfpOff=1 RuleNode corr1.txt ev1.log ev2.log ra1.log ra2.log
echo DONE >> corr1.txt
