#!/bin/bash
# GitHub agent job, one shard. Never fails: errors are in out/.
mkdir -p out; (sudo apt-get install -y -qq valgrind; bash scripts/diag/kb64a/run.sh "$PWD/w") > out/run.log 2>&1; exit 0
