#!/bin/bash
# side.sh NOT_BEFORE(HH:MM today) HOURS_TO_WAIT: waits for a free machine, then stops the match worker once, runs run2.sh, starts the worker again however it ends.
# Free = past the time, no process of the other studies, and the worker itself is on (a study that holds the machine has it off), six looks in a row.
export DISC_DIR=$HOME/disc-side; cd "$DISC_DIR" || exit 1
exec 9> side.lock; flock -n 9 || { echo "already armed"; exit 1; }
say() { echo "$(date -u '+%F %T') $*"; }
T0=$(date -u -d "$1" +%s); END=$(($(date +%s) + $2 * 3600)); n=0
others() { # command lines and working folders of the other two studies
  pgrep -af 'bark\.sh|mq2\.py|after-night\.sh|xray-speed|h768' | grep -v ' side\.sh'
  for p in /proc/[0-9]*; do c=$(readlink "$p/cwd" 2>/dev/null); case $c in *xray-speed*|*768*) echo "$p $c" ;; esac; done
}
say armed
while [ $n -lt 6 ]; do
  [ "$(date +%s)" -gt $END ] && { say "never free, not run"; echo notrun > side.done; exit 1; }
  if [ "$(date +%s)" -ge "$T0" ] && systemctl is-active -q ob-worker && [ -z "$(others)" ]; then n=$((n + 1)); else n=0; fi
  sleep 60
done
U=disc-side-guard-$$
back() { trap - EXIT INT TERM HUP; sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; sudo systemctl stop $U.timer; echo "$1" > side.done; }
# If even this script is killed, systemd starts the worker by itself.
sudo systemd-run -q --unit=$U --on-active=4h systemctl start ob-worker || { say "no guard, not run"; echo notrun > side.done; exit 1; }
trap 'back stopped' EXIT; trap 'exit 1' INT TERM HUP
say "stopping the worker"; sudo systemctl stop ob-worker
export PATH=$HOME/.cargo/bin:$PATH
(cd src && RUSTFLAGS="-C target-cpu=native" cargo build -j4 --release --features disc) > build.log 2>&1 && cp src/target/release/rustduck rd2 && [ "$(echo bench | ./rd2 | tail -1 | cut -d' ' -f1)" = 134095 ] || { say "build or bench failed"; exit 1; }
say "built, running"
# In its own group, so that everything it started can be ended by that group and nothing else.
setsid bash run2.sh 9>&- > run2.log 2>&1 & P=$!
( sleep 12600; kill -TERM -- -$P ) 9>&- 2>/dev/null & W=$!
trap 'kill -TERM -- -$P 2>/dev/null; kill $W 2>/dev/null; back stopped' EXIT
wait $P; rc=$?; kill $W 2>/dev/null
say "run ended, code $rc"
back "code $rc"
exit $rc
