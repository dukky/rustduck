#!/bin/bash
# ev.sh NET...: outputs of the nets NET.bin on h.bin into NET.f32
for n; do nice ./trn rec-eval --rel full --rel-width 512 --head pairwise-skip --net $n.bin --data ${H:-h}.bin --skip 16 --out ${H:-h}.$n.f32 --threads 2 2>/dev/null; done
