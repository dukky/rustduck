. ve/bin/activate
python3 stage2.py run; python3 stage2.py need; python3 judge.py; echo "stage 2 $(date -u +%T)"
ARMS="0 3" python3 pilotN.py 9 3000; echo "neutral $(date -u +%T)"
echo PARTCDONE
