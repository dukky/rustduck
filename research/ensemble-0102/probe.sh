#!/bin/bash
set -eu
cd tmp/ens
for data in g19 g13 t80-mar; do
    file="${DATA:-$HOME/rustduck-data}/kb64a-mix/val-$data.bin"
    for name in "$@"; do
        ./probe ensemble-probe --head pairwise-skip "$name.bin" "${REF:-base1}.bin" "$file" > "$name.$data.tsv"
    done
done
