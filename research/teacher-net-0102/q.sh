R="--buckets 8 --king-buckets kb64-a --head pairwise-skip --rel full --rel-width 512 --rel-clip 127"
nice tgt-pc/release/nnue-trainer fen-eval --net nets/pieces-s2.bin --fens all.fen $R --pawn-pairs near --pair-cols 64 --hot files,king,mob,loose --hot-side right > pieces.out 2> pieces.err
nice ./tr fen-eval --net nets/ap32h-s2.bin --fens all.fen $R --pawn-pairs near --pair-cols 64 --hot files --hot-side right --ap 32 > apfen.out 2> apfen.err
