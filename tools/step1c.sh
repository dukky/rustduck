cd ~/rules1228
for s in 21 22 23 24; do python3 gp3.py g3ev.log RuleNode RfpOff=1 evolve $s 2700 & done; wait
python3 pick2.py RfpOff=1 RuleNode 6 g3ev.log > pick3.txt; echo PICKED >> pick3.txt
export BIN=$PWD/rd BK=$PWD/uho.epd FC=$PWD/fastchess; i=0
for x in off: "rand:RuleNode=e,447,-" "ev3:RuleNode=$(grep ^BEST pick3.txt | cut -d' ' -f3)" "plant:RuleNode=e,60,d,*,-"; do
  i=$((i+1)); bash play.sh m25_${x%%:*} 300 4 $((900+i)) 25000 "RfpOff=1 ${x#*:}"; python3 score.py m25_${x%%:*}.pgn >> m25.txt; done; echo DONE >> m25.txt
