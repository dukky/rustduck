. ve/bin/activate; python3 an.py need; python3 judge.py; echo "observers judged $(date -u +%T)"
for p in main:100000 e0cd:EF76AE29 e54:4F704707; do b=${p%:*}; n=${p#*:}; o=; [ $b = main ] || o="setoption name EvalFile value $HOME/obworker/src/Client/Networks/$n"; echo "speed $b"; for r in 1 2 3; do printf "%s\nbench\nquit\n" "$o" | bin/$b | grep nps | tail -1; done; done
python3 pilot.py 1; echo "pilot $(date -u +%T)"
python3 an_b.py need 1; python3 judge.py; echo "pilot judged $(date -u +%T)"
python3 pilot.py 2; echo "pilot 2 $(date -u +%T)"; python3 an_b.py need 1 2; python3 judge.py
echo PARTBDONE
