#!/bin/bash
# hosttest.sh TRAINER train ARGS...   Is the host or the card the limit here? The training command as it would be run (without --resume);
# a few short runs of it, a few minutes in all. Nothing of the run is kept. First the host alone, with several --threads; then the
# card with the settings as they are, with more batches queued, and with the main thread asleep while it waits.
[ $# -ge 2 ] || { echo "usage: $0 TRAINER train ARGS..."; exit 2; }
T=$(mktemp -d) || exit 1
trap 'rm -f "$T"/net.bin "$T"/net.bin.rel "$T"/net.e1.bin "$T"/net.e1.bin.rel "$T"/log; rmdir "$T"' EXIT
export NNUE_PROGRESS_SECS=0
run() { # label, --max-batches, --threads or "", VAR=value...
  local label=$1 m=$2 th=$3; shift 3
  echo "== $label"
  env "$@" "${CMD[@]}" ${th:+--threads $th} --max-batches "$m" --checkpoint /dev/null --out "$T/net.bin" > "$T/log" 2>&1 || { tail -5 "$T/log"; return; }
  grep -E '^(host|prof)' "$T/log"
}
CMD=("$@")
for t in 4 6 8 10 12; do run "host alone, --threads $t" 600 $t NNUE_CUDA_HOSTONLY=1; done
for r in 1 2; do
  run "as it is ($r)" 2000 "" NNUE_CUDA_PROF=1
  run "3 batches ahead ($r)" 2000 "" NNUE_CUDA_PROF=1 NNUE_CUDA_AHEAD=3
  run "3 batches ahead, blocking wait ($r)" 2000 "" NNUE_CUDA_PROF=1 NNUE_CUDA_AHEAD=3 NNUE_CUDA_SCHED=block
done
