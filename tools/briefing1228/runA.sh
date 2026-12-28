cd $1; K=$2; shift 2; date -u; for k in $(seq 0 $((K-1))); do nice python3 collA.py $k $K "$@" & done; wait; date -u; echo RUNADONE
