#!/bin/bash
# batch.sh LABEL ROUNDS "NAME H E H1 [net]"... : build, time against w1536e4 on the same replayed tree, delete the builds.
# Extra ab2.py entries (same w1536e4 binary, other tape modes) in $EXTRA. Keeps the folder under ~1 GB.
set -u
S=$HOME/agent-runs/shape; cd $S/src; L=$1 R=$2; shift 2; args=()
while pgrep -f "[s]hape/batch.sh" | grep -v -e "^$$\$" -e "^$PPID\$" | grep -q .; do sleep 5; done
[ -x $S/out/w1536e4/v3 ] || tools/shape/build.sh w1536e4 1536 4 32
for x in "$@"; do set -- $x; tools/shape/build.sh $x || exit 1; args+=("$1=$S/out/$1"); done
~/.cargo/bin/cargo clean -q
export TAPE_FENS=$S/gamefens.txt TAPE_DEPTH=${DEPTH:-14} TAPE=$S/g${DEPTH:-14}
[ -s $TAPE ] || printf "bench $TAPE_DEPTH\nquit\n" | TAPE_MODE=rec ~/agent-runs/speed/slot.sh $S/out/w1536e4/v3 | tail -1
MAIN_ENV=TAPE_MODE+replay TAPE_MODE=replay python3 $S/ab2.py run --main $S/out/w1536e4 "${args[@]}" ${EXTRA:-} --rounds $R --depth $TAPE_DEPTH --json $S/$L.json > $S/$L.txt 2>&1
for x in "$@"; do set -- $x; rm -f $S/out/$1/native $S/out/$1/v3 $S/out/$1/build.log; rmdir $S/out/$1; done
cat $S/$L.txt; echo "BATCH_DONE $L"; du -sm $S | cut -f1
