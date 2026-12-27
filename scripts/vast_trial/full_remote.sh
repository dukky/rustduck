#!/bin/bash
# The full run's steps on the rented machine, in /root/kb64a (a link to /root/trial/kb64a). Called by full.py.
set -euo pipefail
export HOME=${HOME:-/root} DEBIAN_FRONTEND=noninteractive
export PATH=/usr/local/cuda/bin:$HOME/.cargo/bin:$PATH
cd ${KB64A_BOX:-/root/kb64a}
RUST=1.99.1 CUDA=12-8        # the desktop's
case $1 in
build)      # [both]: with a 32-wide first layer; "both": also with 16, side by side until `choose`
    apt-get update -qq
    apt-get install -y -qq --no-install-recommends build-essential ca-certificates curl procps python3 \
        cuda-nvcc-$CUDA cuda-cudart-dev-$CUDA cuda-driver-dev-$CUDA > /dev/null
    command -v cargo > /dev/null || curl -sSf --retry 3 https://sh.rustup.rs | sh -s -- -y -q --profile minimal --default-toolchain $RUST
    export RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$PWD/tgt NVCC
    NVCC=$(ls /usr/local/cuda*/bin/nvcc | head -1)
    for t in nnue-trainer nnue-trainer-cuda; do
        cargo build --release --locked --features h1-32 --manifest-path src/tools/$t/Cargo.toml
        cp tgt/release/$t .
    done
    [ "${2:-}" = both ] || exit 0
    mkdir -p bin32 bin16; mv nnue-trainer nnue-trainer-cuda bin32/
    for t in nnue-trainer nnue-trainer-cuda; do
        cargo build --release --locked --manifest-path src/tools/$t/Cargo.toml
        cp tgt/release/$t bin16/
    done
    ;;
choose)     # <shape> <first layer width>
    cp inits/$2.bin Hm1.bin; cp bin$3/nnue-trainer bin$3/nnue-trainer-cuda .
    ;;
download)   # [number of files, smallest first: the rehearsal]
    python3 src/scripts/vast_trial/r2.py download --env-file r2.env --out data --procs ${DOWN_PROCS:-1} --workers ${DOWN_WORKERS:-12} ${2:+--smallest $2} $([ ! -e MANIFEST.json ] || echo --manifest MANIFEST.json)
    rm -f r2.env
    ;;
pin)        # <launcher> [--shape S]: checks every input
    python3 "$2" prepare --machine rented --route full "${@:3}" > pin.json
    sha256sum pin.json
    ;;
go)         # <hash> <launcher> [--last S]: a crash (exit 1) is tried again twice, a stop rule (3) is not
    mkdir -p run/full
    rm -f run/full/ended
    for i in 1 2 3; do
        rc=0; python3 "$3" run --pin pin.json --pin-sha256 "$2" "${@:4}" || rc=$?
        [ $rc = 1 ] || break
        [ $i = 3 ] || sleep ${KB64A_RETRY:-60}
    done
    echo $rc > run/full/ended.tmp; mv run/full/ended.tmp run/full/ended
    ;;
arm)        # <threads> <loader threads>: the 1/10-scale net with both changes, seed 1: the stage "arm" of net-heads/heads-both.py
    mkdir -p arm; cd arm
    NNUE_CUDA_HEAD_CH=1024 ../bin16/nnue-trainer-cuda train --data ../data/sources.list --hidden 1536 --buckets 8 --threads "$2" --stream-stride 4 \
        --loader-threads "$3" --epochs 4 --epoch-size 1707750000 --batch 16384 --king-buckets kb16m-s4 --factorise --lr 2e-4 --lr-end 1e-6 --wdl-skip 4 \
        --lambda 0.5 --head pairwise-skip --half --shuffle-buffer 67108864 --val ../val/val-g13.bin --seed 1 --init ../inits/both.bin --out net.bin \
        --checkpoint /dev/null 2>&1 | tee train.log
    ;;
*) echo "unknown step $1"; exit 64 ;;
esac
