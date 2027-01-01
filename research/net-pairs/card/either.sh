#!/bin/bash
# commit-check: one arm of about 4.2 hours on the card, approved by the coordinator: all pairs with hold-back, or, if that build fails its own check, the approved one without
# either.sh, inside one turn of turn.sh. First ap32h-s2 from the folder net-pairs-hb (its run.sh checks the build on the card first). If no net comes of it and less
# than 45 minutes have gone, ap32-s2 from the folder net-pairs, at once. Later than that nothing more starts: the card is wanted elsewhere, and a person should look.
HB=$HOME/agent-runs/net-pairs-hb OLD=$HOME/agent-runs/net-pairs; t0=$SECONDS
say() { echo "$(date -u +%FT%TZ) $*" | tee -a $HB/either.log; }
say "with hold-back first"; env -u CHECKONLY -u CHECKED -u REHEARSE NPDIR=$HB bash $HB/run.sh ap32h-s2
[ -s $HB/run/ap32h-s2/done.txt ] && { say "DONE with hold-back"; exit 0; }
# As turn.sh: a trainer counts when it has the card's library loaded. If only run.sh died, its trainer may go on.
on_card() { local p; for p in $(pgrep nnue-trainer); do grep -q libcuda /proc/$p/maps 2>/dev/null && return 0; done; return 1; }
told=; while on_card; do [ -n "$told" ] || { say "a trainer still runs on the card: waiting for its end"; told=1; }; sleep 10; done
m=$(((SECONDS - t0) / 60)); say "no net with hold-back after $m min: $(grep -v NP_END $HB/run.log | tail -1)"
[ $m -lt 45 ] || { say "too late for the other"; exit 1; }
say "without hold-back, the approved build"; cd $OLD && env -u NPDIR -u CHECKONLY -u CHECKED -u REHEARSE bash $OLD/run.sh ap32-s2
[ -s $OLD/run/ap32-s2/done.txt ] && say "DONE without hold-back" || { say "FAILED both"; exit 1; }
