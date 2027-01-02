#!/bin/bash
# go.sh "SEEDS MILLIONS ARM..."...: on a server, in ~/dynlayers: trains the lists one after the other with the OpenBench worker stopped once, which is started again however it ends.
# A file `next` with more such lines is read when the lists are through (and emptied), so that work can be added. Log: run.log
cd ~/dynlayers || exit 1
exec 9> run.lock; flock -n 9 || { echo "already running"; exit 1; }
say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }
pgrep -x nnue-trainer > /dev/null && { say "FAILED: a trainer runs"; exit 1; }
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 3
train() { say "$*"; setsid python3 arms.py "$@" >> arms.log 2>&1 9>&- & P=$!; wait $P; say "ended $?"; P=; }
for l in "$@"; do train $l; done
while [ -s next ]; do mv next now; while read -r l; do train $l; done < now; done
say GO DONE
