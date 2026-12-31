#!/bin/bash
# benches.sh: node counts of the controls
cd ~/netmean
b() { e=$1; shift; { for o in "$@"; do echo "setoption name $o"; done; echo bench; echo quit; } | nice -n 19 bin/$e 2>&1 | grep -E "nodes .*nps|panic|rror" | sed "s|^|$e [$*]: |"; }
b main
b mean
b mean "MixFile value nets/rel512c.bin" "Mix value 0"
b mean "MixFile value nets/rel512c.bin" "Mix value 50"
b control "MixFile value nets/main.bin" "Mix value 50"
b control "MixFile value nets/main.bin" "Mix value 100"
b control "MixFile value nets/main.bin" "Mix value 50" "MixScale value 1010"
b mean "MixFile value nets/rel512c.bin" "Mix value 50" "Mix value 0"
b mean "Mix value 50"
b mean "MixFile value nets/main.bin" "Mix value 50"
