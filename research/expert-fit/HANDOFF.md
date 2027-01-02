# Resume the expert screen · 2 January

Branch **expert-fit-0102**, trainer d3f9db72, based on table-tree-0101. Find the existing laptop checkout with `git worktree list | grep expert-fit-0102`. Stay there. Scratch is ignored and local. Keep two threads total, one job at a time. Claude owns lookup-train-0102 separately. See [protocol](README.md).

Started study.sh at about 17:09 UTC. Seed 1 base done (V 0.033929, H 0.029839), lanes running at handoff. About 95 seconds per arm initially. The original session may stop at reset. **Check before starting anything.**

```sh
tail -20 tmp/fit/study.log
pgrep -fl 'expert-fit|nnue-trainer'
python3 scripts/watch.py --every 30 --cmd 'tail -12 tmp/fit/study.log' --done '^DONE$' --fail 'FAILED|Traceback'
```

If stopped, retain tmp/fit/hold.bin (16,777,216 bytes). Run hold.py only if missing or incomplete. An arm is complete when both V and H best-scale lines appear. Rerun the interrupted arm from scratch plus the remaining arguments in study.sh order, dropping completed ones. Example if only base finished, from the worktree root:

```sh
cargo build --release --offline -j1 --manifest-path tools/nnue-trainer/Cargo.toml
python3 -B research/expert-fit/run.py 8388608 1:lanes 1:pm-add 1:pm-cross 2:pm-cross 2:pm-add 2:lanes 2:base >>tmp/fit/study.log 2>&1 && echo DONE >>tmp/fit/study.log
```

After training run `cargo test -j1 --offline --manifest-path tools/nnue-trainer/Cargo.toml --lib cache_inputs_and_derivatives -- --test-threads=1`. Test written, pending. Smoke arm passed training/export parity. The train log val NaN is expected because evaluation runs separately. Check identical WDL skip counts per seed, nonzero slopes, parity, both reload logs. Compute paired gains from tmp/fit/8388608/{seed}-{arm}.{V,H} as little-endian doubles summing loss per 512 positions, group 16 adjacent blocks, resample paired across arms and seeds. Use total loss ratios, positive for improvement. Check raw scale too. Record both seeds, intervals and verdict on branch, update main plan link. Keep results, clear own bulky scratch only when done. No GPU or games authorized by this screen.

**Update** · finish.sh was launched separately, waiting on study.log. Check tmp/fit/finish.log and pgrep before repeating it. It runs report.py into tmp/fit/results.txt then the derivative test into tmp/fit/tests.log. If reset killed that watcher, after DONE run `bash research/expert-fit/finish.sh`. Check for one passed test. Report uses the 8,388,608 folder by default.
