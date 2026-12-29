#!/bin/bash
# commit-check: captures test approved by the owner, one 1/10 net, about 2.3 h of the card; alternative is leaving the 46% v 6% gap untested
# arm.sh check|run: desktop. a-s1's command, seed and trainer (net-data-1226, byte-identical without weights); only the data list differs (arm.data). Start through turn.sh.
cd ~/agent-runs/captures || exit 1
say() { echo "$(date -u +%FT%TZ) $*" | tee -a arm.log; }
fail() { say "ARM captures-s1 FAILED $*"; exit 1; }
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=~/rustduck-data; ND=~/agent-runs/net-data; N="nice -n 19 ionice -c 3 taskset -c 4-7"; C=/mnt/e/rd-captures
R="--epochs 4 --epoch-size 1707750000 --stream-stride 4 --loader-threads 0 --hidden 1536 --buckets 8 --threads 2 --head pairwise --batch 16384 --king-buckets kb64-a --factorise --lr 2e-4 --lr-end 1e-6 --wdl-skip 4 --lambda 0.5 --half --seed 1 --init $D/block2/Hm1.bin"
grep -q CONV_ALL_DONE conv.log || fail "captures not complete"
if [ "$1" = check ]; then
  sha256sum -c --quiet cap.sha || fail "damaged captures"
  (cd $ND && sha256sum -c --quiet inputs.sha) || fail "an input of the control changed"
  python3 - <<'P' > arm.data || exit 1
import re,os
H=os.path.expanduser('~/agent-runs/')
cap=sum(int(re.search(r'(\d+) positions in',open(H+f'captures/pack-{m}.log').read()).group(1)) for m in ('04-apr','05-may','06-jun'))
S=.184; T80=12131464208   # Lc0 positions of the control
out=[]
for f in re.findall(r'--data (\S+)',open(H+'net-data/arms/control').read()):
    out.append('--data '+f+(' --data-weight %.6f'%(1-S) if '/t80/' in f else ''))
for m in ('04-apr','05-may','06-jun'): out.append(f'--data /mnt/e/rd-captures/cap-2024-{m}.rfp --data-weight {S*T80/cap:.6f}')
print('\n'.join(out))
P
  grep -E "t80|rd-cap" arm.data; grep -cE "val|mar" arm.data
  $N $ND/bin/nnue-trainer stream-plan $(cat arm.data) --read 7830000000 --seed 1 --stream-stride 4 2>&1 | grep -E "total|t80|rd-cap|pool8"
  for i in 1 2; do $N $ND/bin/nnue-trainer train $(cat arm.data) $R --shuffle-buffer 1048576 --max-batches 8 --val $ND/chk/val.bin --checkpoint /dev/null --out c$i.bin > c$i.log 2>&1 || fail "check run"; done
  cmp c1.bin c2.bin || fail "run does not repeat"; tail -2 c1.log | cut -c1-300; rm -f c?.bin c?.progress; date -u > cpu.ok; say "CHECK OK"; exit
fi
[ -s cpu.ok ] || fail "run check first"; mkdir -p run
[ "$(df --output=avail -BM / | tail -1 | tr -dc 0-9)" -ge 25000 ] || fail "less than 25 GB free on /"
exec 8<> ~/agent-runs/nets-gpu.lock; flock -w 1800 8 || fail "nets-gpu.lock is held"
say "card's limit $(/usr/lib/wsl/lib/nvidia-smi --query-gpu=power.limit --format=csv,noheader); ARM captures-s1 starts"; t0=$SECONDS
$N $ND/bin/nnue-trainer-cuda train $(cat arm.data) $R --shuffle-buffer 67108864 --val $D/val-g13.bin --checkpoint run/net.ckpt --out run/net.bin > run/train.log 2>&1 8>&-; rc=$?
rm -f run/net.e?.bin; [ $rc = 0 ] || fail "training, code $rc: $(tail -1 run/train.log | cut -c1-200)"
rm -f run/net.ckpt; exec 8>&-; say "TRAINED in $(((SECONDS - t0) / 60)) min, sha256 $(sha256sum < run/net.bin | cut -c1-64)"
nohup setsid $N bash after.sh > after.out 2>&1 < /dev/null &   # the card is free from here
