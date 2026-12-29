# match.sh NAME GAMES TC BIN "extra options of the tree side" : shared tree against today's threads (main-bin), 8 threads each, one game at a time
cd ~/shared1229; mkdir -p g; n=$1
~/smp/bin/fastchess -engine cmd=./${4:-tree-bin} name=tree option.SharedTree=1 $5 -engine cmd=./main-bin name=today \
 -each tc=$3 option.Threads=8 option.Hash=256 proto=uci -openings file=$HOME/smp/UHO_Lichess_4852_v1.epd format=epd order=random -srand 1229${6:-0} \
 -rounds $(($2/2)) -games 2 -repeat -concurrency 1 -recover -resign movecount=3 score=600 -draw movenumber=40 movecount=8 score=8 \
 -ratinginterval 20 -pgnout file=g/$n.pgn notation=uci nodes=true > g/$n.log 2>&1
echo MATCHDONE >> g/$n.log
