#!/bin/bash
# run2.sh: on madrid, in ~/dynlayers: once run.sh has the score of d4, ends it (instead of d1 and d0) and trains d2 on top of faster plain learning; `old:plain` is the finished
# net lin1r3 of the factored-pairs study, which is exactly base+plain: same data, recipe, seed, switches. Worker off until the end. Log: run.log
cd ~/dynlayers || exit 1
say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }
R=runs/$(cat REV)-train3/results.tsv
while ! grep -q "^d4x3z4" $R; do pgrep -f "^bash ./run.sh" > /dev/null || { say "FAILED: run.sh ended without d4"; exit 1; }; sleep 5; done
kill -TERM $(pgrep -f "^bash ./run.sh"); while pgrep -f "^bash ./run.sh" > /dev/null; do sleep 1; done
exec 9> run.lock; flock -w 60 9 || { say "FAILED: lock"; exit 1; }
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 3
say "1 100 old:plain d2x3z4+plain"; setsid python3 arms.py 1 100 old:plain d2x3z4+plain >> arms.log 2>&1 9>&- & P=$!; wait $P; say "ended $?"; P=
say "ALL DONE"
