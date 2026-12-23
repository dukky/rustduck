#!/bin/bash
# Runs on the rented machine as root, in the folder with the uploaded files. Called by trial.py, one step at a time:
#   remote.sh start <name> <command...>   runs a step in the background; <name>.log, <name>.time, <name>.rc say how it went
#   remote.sh build | pool | bullet | disk | net   the steps that are not a plain trainer run
set -uo pipefail
cd "$(dirname "$0")"
T=$PWD
mkdir -p out
export HOME=${HOME:-/root} DEBIAN_FRONTEND=noninteractive
export LD_LIBRARY_PATH=/usr/local/cuda/lib64${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
export PATH=/usr/local/cuda/bin:$HOME/.cargo/bin:$PATH CARGO_TARGET_DIR=$T/tgt
RUST=1.99.1    # the desktop's
CUDA=12-8      # the desktop's; the newest toolkit that still knows its GTX 1080 Ti, so both build the same kernels

case ${1:-} in
start)
    name=$2; shift 2
    rm -f "out/$name.rc"
    nohup setsid bash "$0" step "$name" "$@" > "out/$name.log" 2>&1 < /dev/null &
    echo $! > "out/$name.pid"
    ;;
step)
    name=$2; shift 2
    smi=
    if command -v nvidia-smi > /dev/null; then
        nvidia-smi --query-gpu=utilization.gpu,utilization.memory,clocks.sm,clocks.mem,power.draw,power.limit,temperature.gpu,memory.used \
            --format=csv,noheader,nounits -lms 1000 > "out/$name.gpu" 2> /dev/null &
        smi=$!
    fi
    while :; do cat /proc/loadavg; sleep 5; done > "out/$name.load" &
    smi="$smi $!"
    TIMEFORMAT='%R %U %S'
    { time "$@" 2>&3; } 3>&2 2> "out/$name.time"
    rc=$?
    kill $smi 2> /dev/null
    echo $rc > "out/$name.tmp" && mv "out/$name.tmp" "out/$name.rc"
    ;;
build)
    set -e
    mkdir -p src
    tar xf src.tar -C src
    apt-get update -qq
    apt-get install -y -qq --no-install-recommends build-essential ca-certificates curl \
        cuda-nvcc-$CUDA cuda-cudart-dev-$CUDA cuda-driver-dev-$CUDA > /dev/null
    command -v cargo > /dev/null || curl -sSf --retry 3 https://sh.rustup.rs | sh -s -- -y -q --profile minimal --default-toolchain $RUST
    export NVCC=$(ls /usr/local/cuda*/bin/nvcc | head -1) RUSTFLAGS="-C target-cpu=native"
    "$NVCC" --version | tail -2
    rustc --version
    for t in nnue-trainer nnue-trainer-cuda; do
        cargo build --release --locked --features h1-32 --manifest-path src/tools/$t/Cargo.toml
        cp "tgt/release/$t" .
    done
    sha256sum -- *.bin *.rfp src.tar
    ;;
pool)   # the sample as ready-shuffled 32-byte records: training from it needs no unpacking and no shuffle buffer
    set -e
    ./nnue-trainer unpack sample.rfp pool.tmp
    ./nnue-trainer shuffle --out pool.bin pool.tmp
    rm pool.tmp
    cat pool.bin > /dev/null
    ;;
bullet) # the public trainer Bullet at a pinned commit, with our benchmark program around it
    set -e
    apt-get install -y -qq --no-install-recommends git cuda-nvrtc-dev-$CUDA libcublas-dev-$CUDA > /dev/null
    # libcuda itself comes with the driver; the stub is for the linker only.
    export CUDA_PATH=/usr/local/cuda RUSTFLAGS="-C target-cpu=native -L native=/usr/local/cuda/lib64/stubs"
    cargo test --release --locked --manifest-path src/scripts/vast_trial/bullet-bench/Cargo.toml
    cargo build --release --locked --manifest-path src/scripts/vast_trial/bullet-bench/Cargo.toml
    cp tgt/release/bullet-bench .
    grep -A2 'name = "bullet-trainer"' src/scripts/vast_trial/bullet-bench/Cargo.lock
    ;;
disk)   # MB/s of direct reads, 16 MB at a time, of a file that is not in memory
    set -e
    head -c 2000000000 /dev/urandom > disk.tmp
    sync
    dd if=disk.tmp of=/dev/null bs=16M iflag=direct 2>&1 | tail -1
    rm -f disk.tmp
    ;;
net)    # bytes/s from Cloudflare, where the full data would be stored
    curl -sS -m 60 -o /dev/null -w 'download %{speed_download} bytes/s, %{size_download} bytes\n' 'https://speed.cloudflare.com/__down?bytes=50000000'
    ;;
*)
    echo "unknown step ${1:-}"; exit 64
    ;;
esac
