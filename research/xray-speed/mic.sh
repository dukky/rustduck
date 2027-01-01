# mic.sh: NAME... from NAME.tgz: time of xray::diff alone, updates from 60 game positions in random order
cd ~/agent-runs/xray-speed; while read f; do echo "position fen $f"; echo 'go nodes 3000'; done < g60.txt > in3.txt
for a in "$@"; do n=${a%%:*}; net=x; [ "$n" != "$a" ] && net=${a#*:}; rm -rf src/src; tar xzf $n.tgz -C src 2>/dev/null; [ $n = x0 ] && (cd src; git checkout -q src); python3 micro.py src; cd src; PATH=$HOME/.cargo/bin:$PATH make -s EVALFILE=$PWD/../nets/$net.bin EXE=$PWD/../v/mic 2>&1 | grep -A9 ^error; cd ..
for e in A=1 RUSTDUCK_NO_AVX512=1; do echo $a $e $(for k in 1 2 3; do (cat in3.txt; sleep 8) | env $e v/mic 2>&1 | grep MICRO | cut -d' ' -f2; done); done; done
