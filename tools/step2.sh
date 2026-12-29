cd ~/rules1228; while ! grep -q DONE m25.txt 2>/dev/null; do sleep 5; done
python3 check.py 0 9999 25000 hand.txt > hand_out.txt; echo HANDDONE >> hand_out.txt
export INIT=80
python3 gp3.py s2Lmr.log RuleLmr "" evolve 31 2100 hand_RuleLmr.txt & python3 gp3.py s2Lmr.log RuleLmr "" evolve 32 2100 &
INIT=20 python3 gp3.py s2Hint.log RuleNode RfpOff=1 evolve 33 2100 hint.txt & INIT=20 python3 gp3.py s2Hint.log RuleNode RfpOff=1 evolve 34 2100 hint.txt &
wait
python3 pick2.py none RuleLmr 5 s2Lmr.log > pick_Lmr.txt
python3 pick2.py RfpOff=1 RuleNode 6 s2Hint.log > pick_Hint.txt
export BIN=$PWD/rd BK=$PWD/uho.epd FC=$PWD/fastchess
bash play.sh s2_Lmr 300 4 951 25000 "RuleLmr=$(grep ^BEST pick_Lmr.txt | cut -d' ' -f3)"
bash play.sh s2_Hint 300 4 952 25000 "RfpOff=1 RuleNode=$(grep ^BEST pick_Hint.txt | cut -d' ' -f3)"
H=$(grep -v "^main\|DONE" hand_out.txt | awk '{print $7, $NF}' | sort -g | head -1 | cut -d' ' -f2)
echo "hand best $H" > s2.txt
bash play.sh s2_Hand 300 4 953 25000 "$H"
python3 score.py s2_*.pgn >> s2.txt; echo DONE >> s2.txt
