#!/bin/bash
# commit-check: ceiling test of learned piece states, one card night approved by the owner, preparation only
# build.sh: on the desktop, after the repository's files were put under ~/agent-runs/piece-states/src: builds the feed and the comparison program, makes judged.npz from the two samples of
# branch net-gain-1229 (ps-m0-sample.tsv.gz, ps-m2-sample.tsv.gz beside it), pins everything the night reads. PyTorch: pip install --target /mnt/e/piece-states/lib torch==2.7.1+cu126 numpy==2.2.6 chess==1.11.2
cd ~/agent-runs/piece-states || exit 1
S=src/research/piece-states-1231; N="nice -n 19 taskset -c 4-7"; export PATH=$HOME/.cargo/bin:$PATH CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=$PWD/tgt RUSTFLAGS="-C target-cpu=native" PYTHONPATH=/mnt/e/piece-states/lib PYTHONDONTWRITEBYTECODE=1
ln -sfn ~/agent-runs/xray/src/tools/nnue-trainer $S/trainer
for d in feed rows; do (cd $S/$d && $N cargo build --release 2>&1 | tail -1); done
[ -s judged.npz ] || $N python3 $S/prep.py ps-m0-sample.tsv.gz ps-m2-sample.tsv.gz judged.npz || exit 1
sha256sum $S/{net,run,analyse,check,prep}.py $S/run.sh tgt/release/{libfeed.so,rows} judged.npz steps-ref.json steps.cases $([ -e steps-warm.pt ] && echo steps-warm.pt) $S/steps.py ~/agent-runs/net-data/arms/control ~/agent-runs/net-data/counts.txt > inputs.sha
echo "BUILD_END $(wc -l < inputs.sha) files pinned"
