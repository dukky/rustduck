#!/bin/bash
# show.sh [H=hh] NET...
H=${H:-hh}; A="ship=$H.ship.f32"; for n; do A="$A $n=$H.$n.f32"; done
OPENBLAS_NUM_THREADS=1 ../judge1229/venv/bin/python3 ../thresholds/research/thresholds-0101/ev.py $H.bin $A
