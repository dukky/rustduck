#!/usr/bin/env bash
# Runs on the Vast instance. Everything it needs is in /workspace/<job>/:
#   job.env      arrays and paths written by vast.py
#   rustduck/    source checkout (no target/, .git or net/)
#   data/        packed .rfp / 32-byte .bin sources (or downloaded from URLs)
#   val.bin      validation set
#   out/         checkpoints and run.eN.bin
#   logs/        train.log
#
# The trainer's own stream loader does the data work: --data points at a
# manifest of chunks, so there is no shuffled pool copy in RAM or on disk.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$ROOT/job.env"
mkdir -p "$OUT_DIR" "$LOG_DIR" "$DATA_REMOTE"

if [ "${BUILD:-1}" = "1" ]; then
  if ! command -v cargo >/dev/null 2>&1; then
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq build-essential curl git rsync ca-certificates >/dev/null
    curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    # shellcheck disable=SC1091
    source "$HOME/.cargo/env"
  fi
  export CUDA_HOME="${CUDA_HOME:-/usr/local/cuda}"
  export PATH="$CUDA_HOME/bin:$PATH"
  export NNUE_CUDA_ARCH="${NNUE_CUDA_ARCH:-compute_86}"
  export RUSTFLAGS="${RUSTFLAGS:--C target-cpu=x86-64-v3}"
  echo "[bootstrap] building CUDA trainer for ${NNUE_CUDA_ARCH}" | tee -a "$LOG_DIR/bootstrap.log"
  FEATURES=()
  if [ -n "${CARGO_FEATURES:-}" ]; then FEATURES=(--features "$CARGO_FEATURES"); fi
  cargo build --release "${FEATURES[@]}" \
    --manifest-path "$REPO_DIR/tools/nnue-trainer-cuda/Cargo.toml" \
    >>"$LOG_DIR/bootstrap.log" 2>&1
fi

if [ "${#DATA_URLS[@]}" -gt 0 ]; then
  for u in "${DATA_URLS[@]}"; do
    fn="$(basename "${u%%\?*}")"
    echo "[bootstrap] fetching $fn" | tee -a "$LOG_DIR/bootstrap.log"
    curl -L --fail --retry 5 --retry-delay 10 -o "$DATA_REMOTE/$fn" "$u"
  done
fi

# The trainer's streaming loader accepts a manifest of .rfp/.bin files.
find "$DATA_REMOTE" -type f \( -name '*.rfp' -o -name '*.bin' \) | sort >"$ROOT/manifest.txt"
if [ ! -s "$ROOT/manifest.txt" ]; then
  echo "[bootstrap] no .rfp/.bin data in $DATA_REMOTE" | tee -a "$LOG_DIR/bootstrap.log"
  exit 1
fi
echo "[bootstrap] $(wc -l <"$ROOT/manifest.txt") data files" | tee -a "$LOG_DIR/bootstrap.log"

RESUME=()
if [ -f "$OUT_DIR/run.ckpt" ]; then
  RESUME=(--resume "$OUT_DIR/run.ckpt")
  echo "[bootstrap] resuming $OUT_DIR/run.ckpt" | tee -a "$LOG_DIR/bootstrap.log"
fi

# Trainer writes its checkpoint at each epoch boundary. The controller copies
# out/ locally while this runs, so a preemption loses at most the current
# epoch. Keep epochs short in the job spec for interruptible instances.
set -x
exec "$TRAINER" train \
  --data "$ROOT/manifest.txt" \
  --val "$VAL_REMOTE" \
  --out "$OUT_DIR/run.bin" \
  --checkpoint "$OUT_DIR/run.ckpt" \
  "${RESUME[@]}" \
  "${TRAIN_ARGS[@]}"
