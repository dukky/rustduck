#!/bin/bash
# The run with relations from end to end without a rented machine (docs/rel-full-run.md): this machine plays the rented one and the desktop.
# commit-check: no net comes of it: seven very short epochs (five for h1024pp), minutes; the only test of the hand-over before money is spent
# usage: rel_rehearsal.sh rel256|rel512|h1024pp BOX [cpu]   BOX: an empty place for about 12 GB. KB64A_REHEARSAL_SUB: positions an epoch, more than the smoke test's 131,072. With `cpu` the CPU
# trainer plays the card. The trainer is killed after its first checkpoint; after the second epoch "the money ends" in the middle of the main stage.
set -euo pipefail
S=$1 BOX=$2; HERE=$(cd "$(dirname "$0")/../.." && pwd); B=${BINS:-$HOME/agent-runs/rel-full}
[ ! -e "$BOX" ] || { echo "$BOX exists"; exit 1; }
export KB64A_BOX=$BOX KB64A_RETRY=2 KB64A_CPUS=${KB64A_CPUS:-4-7} KB64A_REHEARSAL_SUB=${KB64A_REHEARSAL_SUB:-16777216}
say() { echo "$(date -u +%T) $*"; }
mkdir -p "$BOX"/{val,inits,data,fake,home/kb64a-$S/full}
git -C "$HERE" archive --prefix=src/ HEAD scripts tools | tar x -C "$BOX"
D=$HOME/rustduck-data; cp $D/val-g13.bin $D/val-g19.bin $D/t80/val-t80-mar.bin "$BOX/val/"
for f in $(ls -S $D/ci9/s*.rfp | tail -3); do ln -s "$f" "$BOX/data/"; done; ls "$BOX/data" | grep rfp > "$BOX/sources.tmp"; mv "$BOX/sources.tmp" "$BOX/data/sources.list"
cp -r $B/bin16 $B/bin32 "$BOX/"
if [ "${3:-}" = cpu ]; then
    export KB64A_STANDIN=1 KB64A_CPUS=0-3,8-11
    cp "$BOX/bin16/nnue-trainer" "$BOX/bin16/nnue-trainer-cuda"
    printf '#!/bin/bash\nexit 1\n' > "$BOX/fake/pgrep"; chmod +x "$BOX/fake/pgrep"; export PATH=$BOX/fake:$PATH      # another trainer may use the card meanwhile
fi
cd "$BOX"; P=src/scripts/kb64a_rehearsal.py
python3 - "$S" <<'P'
import json, shutil, sys
sys.path.insert(0, "src/scripts")
import kb64a_full_run as q
s = sys.argv[1]; sha, start = q.facts(s)
shutil.copy(q.SHAPES[s]["init"], f"inits/{s}.bin"); assert q.sha256(f"inits/{s}.bin") == sha
json.dump({"sha256": sha, "val_g13_quantized": start}, open(f"inits/{s}.json", "w"))
P
do="bash src/scripts/vast_trial/full_remote.sh"
$do choose $S 16; h=$($do pin $P --shape $S | tail -1 | cut -d' ' -f1); [ ${#h} = 64 ]; say "pinned $h"
setsid $do go $h $P --threads ${KB64A_THREADS:-4} --loader-threads $((${KB64A_THREADS:-4} / 2)) > run.out 2>&1 < /dev/null & go=$!
trainer() { /usr/bin/pgrep -f "^(nice .*)?$BOX/nnue-trainer-cuda train .*--out $BOX/run/full/main.bin" || true; }
until [ -e run/full/main.safe.ckpt ] || ! kill -0 $go 2>/dev/null; do sleep 0.5; done
alive() { kill -0 $go 2>/dev/null || { tail -5 run.out; say "FAILED: the launcher ended"; exit 1; }; }
alive; kill -9 $(trainer) || true; say "trainer killed after its first checkpoint"
until grep -q 'main 2/' run/full/summary.log || ! kill -0 $go 2>/dev/null; do sleep 0.5; done
alive; kill -- -$go; sleep 1; kill -9 $(trainer) 2>/dev/null || true; say "the money has ended"
grep -q -- '--resume' run/full/summary.log || { tail -5 run.out; say "FAILED: no resume"; exit 1; }
H=$BOX/home/kb64a-$S
python3 - "$BOX/run/full" "$H/full" <<'P'
import sys
from pathlib import Path
sys.path.insert(0, "src/scripts")
import kb64a_pull
kb64a_pull.pull(["bash", "-c"], sys.argv[1], Path(sys.argv[2]), {})
Path(sys.argv[2], "rental-over.json").write_text('{"destroyed": true}')
P
ls "$H/full"; rm -rf run
python3 $P adopt --shape $S; python3 $P prepare --machine desktop --route full --shape $S > "$H/pin.json"
python3 $P run --wait --pin "$H/pin.json" --pin-sha256 "$(sha256sum "$H/pin.json" | cut -d' ' -f1)" >> run2.out 2>&1 || { tail -5 run2.out; say "FAILED"; exit 1; }
cat "$H/full/summary.log" "$H/full/done.json"; ls -la "$H/full"; say "REHEARSAL_OK $S"
