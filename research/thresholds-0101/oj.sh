#!/bin/bash
for n; do for d in m0 m2; do nice ./trn rec-eval --rel full --rel-width 512 --head pairwise-skip --net $n.bin --data $d.rec --out $d.$n.f32 --threads 2 2>/dev/null; done; done
