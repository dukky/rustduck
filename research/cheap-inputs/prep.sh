#!/bin/bash
# prep.sh: held-out set H (positions of other chunks that training never sees) and the donors of the shuffled controls
cd ~/cheap; T=target-tr/release/nnue-trainer
$T pack data/held.rfp data/held/*.rfp | tail -1
$T holdout data/H.bin data/held.rfp data/train/*.rfp
$T unpack data/train/s84.rfp data/d1.bin | tail -1
$T unpack data/train/t80-2024-05-may.rfp data/d2.bin | tail -1
python3 - <<'P'
import os, random
random.seed(5)
with open('data/donor.bin', 'wb') as o:
    for f in ('data/d1.bin', 'data/d2.bin'):
        n = os.path.getsize(f) // 32
        with open(f, 'rb') as b:
            for i in sorted(random.sample(range(n), 600000)): b.seek(32 * i); o.write(b.read(32))
P
rm data/d1.bin data/d2.bin
ls -la data
