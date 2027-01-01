# cmp.sh SRCA NETA SRCB NETB [ENV]: instructions and cycles a node by function, differences
cd ~/agent-runs/xray-speed; export PATH=$HOME/.cargo/bin:$PATH CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=1; P=~/agent-runs/speed/perf
for k in "a $1 $2" "b $3 $4"; do set -- $k "$5"; [ -f pv/$2-$3 ] || { rm -rf src/src; tar xzf $2.tgz -C src 2>/dev/null; mkdir -p pv; N=; [ $3 = none ] || N=$PWD/nets/$3.bin; (cd src; CARGO_TARGET_DIR=$PWD/../tprof make -s EVALFILE=$N EXE=/dev/null > /dev/null 2>&1); cp tprof/release/rustduck pv/$2-$3; }
for e in instructions cycles branch-misses; do c=1000003; [ $e = branch-misses ] && c=10007; env $E $P record -q -e $e:u -c $c -o $1-$e.data python3 drive.py pv/$2-$3 > /dev/null 2>&1; $P report -i $1-$e.data --stdio --no-children -F sample,symbol 2>/dev/null | grep -v '^#' | grep -v '^$' | sed "s/^ */$1 $e /"; done; done > cmp.txt
python3 cmp.py
