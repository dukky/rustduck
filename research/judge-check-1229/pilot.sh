cd ~/judge1229; until grep -q SIGDONE build2.log; do sleep 10; done
cp judges.txt judges_main.txt; cp judges_pilot.txt judges.txt
python3 run.py arms 0 500 && python3 run.py judge 0 500; cp judges_main.txt judges.txt; echo PILOTDONE
