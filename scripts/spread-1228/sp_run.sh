# sp_run.sh <name> <first> <count> <parts> <deep> <dump 0|1> <forefile> <arms...>: parts beyond the first wait for the fortress study
cd ~/spread1228; n=$1; f=$2; c=$3; P=$4; D=$5; du=$6; ff=$7; shift 7
run() { d=-; [ $du = 1 ] && d=$n.$1.dump; printf "setoption name Hash value 64\nsplive roots.txt $1 $P $n.$1.txt 100000 1000000 $f $c $ff $D $d $A\nquit\n" | nice -n 5 ./$BIN > /dev/null 2> $n.$1.err; }
A="$*"; BIN=${BIN:-sp}
run 0 &
while pgrep -f "[p]ass3.py|[w]eakrun.py" > /dev/null; do sleep 10; done
for p in $(seq 1 $((P-1))); do run $p & done; wait; date > $n.done
