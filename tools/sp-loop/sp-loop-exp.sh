cd ~/agent-runs/speed/sp-loop/src && git fetch -q origin && git checkout -q -f --detach origin/sp-loop-exp
RUSTFLAGS="-C target-cpu=native" nice -n 19 taskset -c 4-7 ~/.cargo/bin/cargo build --release --features tune -j 2 2>&1 | grep -E "^error" -A8
cp target/release/rustduck ../exp-tune; cd ..
run() { n=$1; shift; { for o in "$@"; do echo "setoption name ${o%=*} value ${o#*=}"; done; echo "bench 9"; echo "bench 15"; echo quit; } | nice -n 19 taskset -c 4-7 ./exp-tune | grep -E "stats|searched" | sed "s/^/$n /"; nice -n 19 taskset -c 4-7 python3 depthsuite.py ./exp-tune uho.txt 14 "$@" > uho.$n; }
run base & run etc4 EtcMinDepth=4 & run etc6 EtcMinDepth=6 & wait
run etc4f EtcMinDepth=4 EtcFirst=1 & run etc4s EtcMinDepth=4 EtcSlack=2 & run qr2 QsRecaptureFrom=2 & wait
run qr4 QsRecaptureFrom=4 & run qr6 QsRecaptureFrom=6 & wait
python3 - <<'P'
import math,statistics as st
R=lambda n:[int(l.split()[0]) for l in open('uho.'+n) if not l.startswith('TOTAL')]
M=lambda n:[l.split()[1] for l in open('uho.'+n) if not l.startswith('TOTAL')]
b=R('base')
for n in 'etc4 etc6 etc4f etc4s qr2 qr4 qr6'.split():
    x=[math.log(a/c) for a,c in zip(R(n),b)]; m=st.mean(x); e=1.99*st.stdev(x)/len(x)**.5
    print(n,f'{100*(math.exp(m)-1):+.1f}% [{100*(math.exp(m-e)-1):+.1f}, {100*(math.exp(m+e)-1):+.1f}]', sum(p!=q for p,q in zip(M(n),M('base'))),'moves differ')
P
