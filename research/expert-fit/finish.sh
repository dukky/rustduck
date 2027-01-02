#!/bin/bash
set -euo pipefail
python3 scripts/watch.py --every 25 --stall-min 6 --cmd 'tail -8 tmp/fit/study.log' --done '^DONE$' --fail 'FAILED|Traceback'
python3 research/expert-fit/report.py | tee tmp/fit/results.txt
cargo test -j1 --offline --manifest-path tools/nnue-trainer/Cargo.toml --lib cache_inputs_and_derivatives -- --test-threads=1 >tmp/fit/tests.log 2>&1
grep '1 passed' tmp/fit/tests.log
