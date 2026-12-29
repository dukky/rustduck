cd ~/rules1228; while pgrep -f "python3 [g]en.py" >/dev/null; do sleep 5; done
for n in 5000 10000 25000; do python3 check.py 0 2400 $n anch.txt; done > step0.txt 2>&1
head -2 anch.txt > a2.txt; python3 check.py 0 2400 100000 a2.txt >> step0.txt 2>&1
export BIN=$PWD/rd BK=$PWD/uho.epd FC=$PWD/fastchess
bash play.sh off5k 500 4 11 5000 "RfpOff=1"
bash play.sh rfp60_5k 500 4 12 5000 "RfpOff=1 RuleNode=e,60,d,*,-"
bash play.sh flat_5k 500 4 13 5000 "RfpOff=1 RuleNode=e,200,-"
bash play.sh off25k 400 4 14 25000 "RfpOff=1"
python3 score.py *5k.pgn >> step0.txt; echo DONE >> step0.txt
