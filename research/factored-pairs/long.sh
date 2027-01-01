#!/bin/bash
# long.sh PID, on nuremberg in ~/factored: does the gain of larger steps for the piece rows last? (docs/factored-pairs-2027-01-01.md)
# Waits for PID (the MCTS run) to end and for three minutes without any MCTS or training process; then, with the OpenBench worker stopped once, the control and fast3 on
# 400 million positions of train8 (one in eight a pass, four passes, no position twice); if both are in before 05:00 UTC, seed 2 at 100 million. Starts the worker
# again however it ends. Not started after 07:00 UTC. Log: long.log
cd ~/factored || exit 1
exec 8> ~/netpairs/wrap.lock; flock -n 8 || { echo "netpairs holds its lock"; exit 1; }
say() { echo "$(date -u +%FT%TZ) $*" >> long.log; }
late() { [ "$(date +%s)" -ge "$(date -u -d "$1" +%s)" ]; }
say "waiting for $1"; quiet=0
while [ $quiet -lt 9 ]; do
  sleep 20; late "2027-01-02 07:00" && { say "FAILED: never free, not started"; exit 1; }
  if kill -0 "$1" 2>/dev/null || pgrep -f 'mcts|scale0101|lockstep|nnue-trainer|night[0-9]*\.sh' > /dev/null; then quiet=0; else quiet=$((quiet + 1)); fi
done
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 3; say "worker $(systemctl is-active ob-worker)"
run() { say "arms $*"; T=8 setsid python3 arms.py "$@" >> arms.log 2>&1 8>&- & P=$!; wait $P; r=$?; P=; say "ended $r"; return $r; }
run 1 400 base+s8 fast3+s8 || exit 1
if late "2027-01-02 05:00"; then say "too late for seed 2"; else run 2 100 old:base+s8 fast3+s8 base fast3; fi
say "ALL DONE"
