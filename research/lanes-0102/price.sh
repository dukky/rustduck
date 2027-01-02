#!/bin/bash
# price.sh TREE [ROUNDS]: run in a checkout of the branch on an idle x86 Linux machine. The price of the plain lanes in time a node,
# one search tree (weights into the head of zero), builds interleaved in random order:
#   base    today's net with pawn-pair rows of zeros
#   copy    the same binary under another name: the control
#   lanes   with the lanes' tables of TREE (the trainer's `<net>.tree`)
#   sparse  the same, leaving out pairs of codes that are both zero (LANES_SPARSE=1)
#   rows    lanes stopped after the rows (LANES_PART=rows): what they cost
#   codes   lanes stopped after the codes; lanes less this is the way into the head
# About 5 minutes of building and 1 minute per 5 rounds.
set -e
tree=$(realpath "$1"); rounds=${2:-20}
mkdir -p bin timing
python3 research/lanes-0102/zeropairs.py net/nnue.bin net/rel.bin timing/base.bin
python3 scripts/lanes_pack.py timing/base.bin "$tree" timing/lanes.bin --zero-u
make -s EVALFILE="$PWD/timing/base.bin" EXE=bin/base
cp bin/base bin/copy
make -s EVALFILE="$PWD/timing/lanes.bin" EXE=bin/lanes
LANES_SPARSE=1 make -s EVALFILE="$PWD/timing/lanes.bin" EXE=bin/sparse
LANES_PART=rows make -s EVALFILE="$PWD/timing/lanes.bin" EXE=bin/rows
LANES_PART=codes make -s EVALFILE="$PWD/timing/lanes.bin" EXE=bin/codes
python3 research/lanes-0102/price.py "$rounds" 13 base copy lanes sparse rows codes
