#!/bin/bash
# GitHub agent job, one shard: every test of branch kb64a-full-prep. Never fails: results are in out/.
mkdir -p out; O=$PWD/out
( git fetch -q --depth 1 https://github.com/dukky/rustduck.git kb64a-full-prep && git worktree add -q --detach t FETCH_HEAD && cd t && git log -1 --oneline
  cargo build --release 2>&1 | tail -1; cargo test --release 2>&1 | grep -E "^test result|FAILED|panicked|kb64|^error"
  printf 'perfttest\nselftest 200\nbench\nquit\n' | ./target/release/rustduck | grep -iE "fail|pass|ok|nodes" | tail -15
  for f in "" "--features h1-32"; do cargo test --release $f --manifest-path tools/nnue-trainer/Cargo.toml 2>&1 | grep -E "^test result|FAILED|panicked|remap|^error"; done
  python3 scripts/test_kb64a_full_run.py 2>&1 | tail -4; python3 scripts/test_netloop.py 2>&1 | tail -4; echo TESTSDONE ) > "$O/tests.log" 2>&1; exit 0
