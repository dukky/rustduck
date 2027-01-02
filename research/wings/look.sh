T=$CARGO_TARGET_DIR/release/nnue-trainer; n=$1; h=$2; shift 2
echo "== $n"; $T wings-look $D/nets/$n-s1-h$h.e1.bin $D/v.bin 8 kb8m 0.5 300000 --head pairwise-skip --rel full --rel-width $((h/2)) --rel-clip 127 --pawn-pairs near --pair-cols $((h/16)) --hot files --hot-side right --wings-plant 0.15 "$@" 2>/dev/null
