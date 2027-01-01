#!/bin/bash
# fetch.sh, on the Mac: streams slices from the desktop straight to nuremberg (nothing is stored here). Less related data: many more games, to be read with --stream-stride 8.
# Stops for good if the card's trainer falls more than 3% below RATE (positions a second, in millions, over its last minute).
V="$HOME/rustduck-data/vssh nuremberg"; D=$HOME/rustduck-data/dssh; R=/home/andreas/rustduck-data; S=$(base64 < "$(dirname "$0")/slice.py" | tr -d '\n'); LOG=$1 RATE=$2
$V 'mkdir -p ~/netpairs/data/train8'
get() { n=$(basename "$1")
  $D "echo $S | base64 -d > /dev/shm/slice-np.py; nice -n 19 ionice -c3 python3 -I /dev/shm/slice-np.py $1 $2" | $V "cat > ~/netpairs/data/train8/$n" || echo "FAILED $1"
  r=$($D "tail -n 400 $LOG | grep -oE '[0-9.]+M pos/s .last' | tail -1 | cut -dM -f1"); echo "$(date -u +%T) $n done, card at $r"
  awk -v r="$r" -v w="$RATE" 'BEGIN { exit !(r + 0 > 0 && r < 0.97 * w) }' && { sleep 65; r=$($D "tail -n 400 $LOG | grep -oE '[0-9.]+M pos/s .last' | tail -1 | cut -dM -f1"); awk -v r="$r" -v w="$RATE" 'BEGIN { exit !(r < 0.97 * w) }' && { echo "STOPPED: card at $r"; exit 1; }; }; }
for m in 2024-01-jan 2024-02-feb 2024-04-apr 2024-05-may 2024-06-jun; do get $R/t80/t80-$m.rfp 1700; done
for s in 75 80 90 98; do get $R/ci9/s$s.rfp 220; done
for s in D2006 D2010 D2014 D2025 D2030 D2036 D2041 D2050 D2053 D2071; do get $R/local/$s.rfp 620; done
$D 'unlink /dev/shm/slice-np.py'; $V 'du -sh ~/netpairs/data/train8; ls ~/netpairs/data/train8 | wc -l'; echo COPIED
