#!/bin/bash
# run4.sh: on madrid, in ~/dynlayers, after run3.sh: does the gain survive a wider net? The control and q2, at its better rate, at 512 columns. Log: run.log
cd ~/dynlayers || exit 1
say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }
while pgrep -f "^bash ./run[23].sh" > /dev/null; do sleep 5; done
exec 9> run.lock; flock -w 60 9 || { say "FAILED: lock"; exit 1; }
Q=$(python3 - "runs/$(cat REV)-train3/results.tsv" <<'P'
import sys
t = {l.split('\t')[0]: sum(float(x) / b for x, b in zip(l.split('\t')[5:7], (0.025966, 0.021743))) for l in open(sys.argv[1]) if l.split('\t')[1:3] == ['1', '100']}
print(min(('q2x1z4', 'q2x3z4'), key=lambda a: t[a]))
P
) || { say "FAILED: choose"; exit 1; }
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 3
say "1 100 base+h512 $Q+h512"; setsid python3 arms.py 1 100 "base+h512" "$Q+h512" >> arms.log 2>&1 9>&- & P=$!; wait $P; say "ended $?"; P=
say "ALL DONE, width too"
