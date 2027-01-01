#!/bin/bash
# start.sh, on the Mac: data from one server to the other through here (nothing stored), the trainer's source, its build, then the night. Needs the worker on the second server to be active.
V=$HOME/rustduck-data/vssh; here=$(cd "$(dirname "$0")/../.." && pwd); set -e -o pipefail
[ "$($V warsaw 'systemctl is-active ob-worker' || true)" = active ] || { echo "worker not active"; exit 1; }
$V warsaw 'mkdir -p ~/wings/data/train ~/wings/nets ~/wings/src; df -h / | tail -1'
$V plumstead 'cd ~/cheap/data && nice ionice -c3 tar cf - train H.bin val-g13.bin donor.bin' | $V warsaw 'cd ~/wings/data && tar xf -'
git -C "$here" archive HEAD tools/nnue-trainer scripts/diag research/wings | $V warsaw 'cd ~/wings/src && tar xf - && cp research/wings/*.sh research/wings/arms.py ~/wings/ && chmod +x ~/wings/*.sh'
for m in plumstead:cheap warsaw:wings; do $V ${m%%:*} "cd ~/${m##*:}/data && nice sha256sum train/* H.bin val-g13.bin donor.bin | sha256sum"; done
$V warsaw 'cd ~/wings/src/tools/nnue-trainer && PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$HOME/wings/target nice cargo build --release -j3 2>&1 | tail -1'
