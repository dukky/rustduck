#!/bin/bash
set -eu
for seed in 1 2 3; do
    RD_AUX=.025 bash research/ensemble-0102/train.sh "weak$seed" "$seed"
done
bash research/ensemble-0102/probe.sh weak1 weak2 weak3
