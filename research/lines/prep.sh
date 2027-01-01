#!/bin/bash
# prep.sh, in ~/lines on the server of the nets, data/ in place: trainer with its tests, vocabularies from the training files (every 40th position), ranks of H3
cd ~/lines || exit 1; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$HOME/lines/tgt-tr
(cd src/tools/nnue-trainer && cargo test --release 2>&1 | grep -E "test result|FAILED|error" ; cargo build --release 2>&1 | tail -1) && cp $CARGO_TARGET_DIR/release/nnue-trainer .
mkdir -p voc nets err; cp src/research/lines/auto.py src/research/lines/arms.py src/research/lines/compare.py .
for s in a7+seen a7+seen+two; do ./nnue-trainer lines-count $s 32768 voc/$s.voc 40 data/train3/*.rfp | grep patterns & done; wait
./nnue-trainer lines-rank a7+seen voc/a7+seen.voc data/H3.bin data/H3.rank; sha256sum data/H3.bin data/val-g13.bin voc/*.voc; ls -la data data/train3
