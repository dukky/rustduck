#!/bin/bash
# fetch.sh, on the Mac: streams slices from the desktop to the server (nothing is stored here or there). 54% Lc0, 46% own, by chunks of 65,536 positions.
V="$HOME/rustduck-data/vssh plumstead"; D=$HOME/rustduck-data/dssh; R=/home/andreas/rustduck-data; S=$(base64 < slice.py | tr -d '\n')
$V 'mkdir -p ~/cheap/data/train ~/cheap/data/held ~/cheap/nets'
get() { # file chunks
  for h in 0 1; do
    d=train; [ $h = 1 ] && d=held
    n=$(basename "$1")
    $D "echo $S | base64 -d > /dev/shm/slice-cheap.py; nice ionice -c3 python3 /dev/shm/slice-cheap.py $1 $2 $h 1" | $V "cat > ~/cheap/data/$d/$n" || echo "FAILED $1 $h"
  done; }
for m in 2024-01-jan 2024-02-feb 2024-04-apr 2024-05-may 2024-06-jun; do get $R/t80/t80-$m.rfp 412; done
for s in 68 84 104; do get $R/ci9/s$s.rfp 133; done
for s in D2008 D2024 D2033 D2043 D2056 D2082; do get $R/local/$s.rfp 226; done
$D 'cat /home/andreas/rustduck-data/val-g13.bin' | $V 'cat > ~/cheap/data/val-g13.bin'
$D 'rm /dev/shm/slice-cheap.py; sha256sum /home/andreas/rustduck-data/val-g13.bin'; $V 'sha256sum ~/cheap/data/val-g13.bin; du -sh ~/cheap/data; ls -la ~/cheap/data/train ~/cheap/data/held'
