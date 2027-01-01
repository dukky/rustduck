# mean active facts a side of each family; T = the trainer, run beside val-g13.bin
T=${T:-nnue-trainer}; R="--rel full --rel-width 64 --rel-clip 127"
a() { n=$1; shift; echo "$n: $($T active val-g13.bin kb8m "$@")"; }
a rel $R; a xray $R --xray; a pairs $R --pawn-pairs near
for s in files king mob loose ctrl files,king,mob,loose,ctrl; do a $s $R --hot $s; done; a files-S $R --hot files --hot-into s; a all-S $R --hot files,king,mob,loose --hot-into s
