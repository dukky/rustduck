V=~/rustduck-data/rescore-1226/an/rec-all.bin
R="--buckets 8 --king-buckets kb64-a --threads 1 --head pairwise-skip --rel full --rel-width 512 --rel-clip 127"
mkdir -p dump
d(){ n=$1; shift; nice ./tr eval --net nets/$n.bin --val $V $R "$@" --dump dump/$n 2>&1 | tail -2; ls -l dump/$n; nice ./tr eval --net nets/$n.bin --val $V $R "$@" | tail -1; }
d ap32h-s2 --pawn-pairs near --pair-cols 64 --hot files --hot-side right --ap 32
d pf-s2 --pawn-pairs near --pair-cols 64 --hot files --hot-side right
d pairs-s2 --pawn-pairs near
d pieces-s2 --pawn-pairs near --pair-cols 64 --hot files,king,mob,loose --hot-side right
d ctl-s2
d main
d h1024bl
