#!/bin/bash
# start.sh WORKERS "CHUNKS": build this branch on a server, check it, run kill.sh there. 2 games a worker, about 600 MB a game.
# Split of the 50 chunks by speed (every server plays all arms alike): nuremberg 4 "0..19", london 3 "20..28", warsaw 3 "29..36", madrid 2 "37..44", barking 2 "45..49".
export PATH=$HOME/.cargo/bin:$PATH; cd "$(dirname "$0")" || exit 1; D=$HOME/selftaught; mkdir -p $D
(cd ../.. && RUSTFLAGS="-C target-cpu=native" nice cargo build --release > $D/build.log 2>&1 && cp target/release/rustduck $D/rd) || { echo "FAILED build"; exit 1; }
cp kill.sh threshold.txt random.txt openings.epd $D/; cd $D; [ -x fastchess ] || { echo "FAILED no fastchess"; exit 1; }
printf 'bench\nquit\n' | ./rd | grep -q '^109426 nodes' || { echo "FAILED bench"; exit 1; }
free=$(free -m | awk '/^Mem/{print $7}'); [ $free -ge $((1300 * $1)) ] || { echo "FAILED memory: $free MB"; exit 1; }
echo "start $(date -u +%H:%M), $free MB free"; exec ./kill.sh "$1" "$2"
