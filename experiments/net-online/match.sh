# match.sh DIR ROUNDS SEED "options of a"
mkdir -p $1; cd $1
exec nice -n 10 $HOME/rustduck-data/local-kit/fastchess -engine cmd=${BIN:-../lab3} name=a ${=4} -engine cmd=${BIN:-../lab3} name=off option.OnlineMode=0 -each proto=uci tc=inf nodes=${N:-100000} option.Hash=16 -openings file=$HOME/rustduck-data/local-kit/UHO_Lichess_4852_v1.epd format=epd order=random -srand $3 -repeat -games 2 -rounds $2 -concurrency 1 -resign movecount=3 score=600 -draw movenumber=40 movecount=8 score=8 -ratinginterval 10 > log 2>&1
