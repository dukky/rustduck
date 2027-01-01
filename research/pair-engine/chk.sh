cd /private/tmp/claude-501/s/808620566713/scratchpad/pair-engine
PAIR_MEASURE=1 RUSTFLAGS="-C target-cpu=haswell" cargo check -j4 --target x86_64-unknown-linux-gnu --target-dir ../pe/tgt-x86 2>&1 | grep -E "^error" -A12
