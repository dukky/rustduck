#!/bin/bash
./trn eval --net $1.bin --val ~/rustduck-data/val-g19.bin --buckets 8 --king-buckets kb64-a --head pairwise-skip --rel full --rel-width 512 --lambda 0.5 --best-scale --threads 2 2>/dev/null | tr '\n' ' '; echo
