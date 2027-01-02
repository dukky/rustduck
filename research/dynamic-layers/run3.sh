#!/bin/bash
# run3.sh: on madrid, in ~/dynlayers, after run2.sh: the two controls at x1, since d2 learned better at x1 than at x3 (the rule in the notes: each form its own rate). Log: run.log
cd ~/dynlayers || exit 1
say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }
while pgrep -f "^bash ./run2.sh" > /dev/null; do sleep 5; done
exec 9> run.lock; flock -w 60 9 || { say "FAILED: lock"; exit 1; }
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 3
say "1 100 q2x1z4 n2x1z4"; setsid python3 arms.py 1 100 q2x1z4 n2x1z4 >> arms.log 2>&1 9>&- & P=$!; wait $P; say "ended $?"; P=
say "ALL DONE, controls too"
