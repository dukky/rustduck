cd ~/agent-runs/speed/sp-loop/src && git fetch -q origin && git checkout -q -f --detach origin/sp-loop-shadow
RUSTFLAGS="-C target-cpu=native" nice -n 19 taskset -c 4-7 ~/.cargo/bin/cargo build --release --features tune -j 2 2>&1 | grep -E "^error" -A8
cp target/release/rustduck ../shadow; cd ..
cat > shadow.py <<'P'
import subprocess,sys
from collections import defaultdict
import math
T=defaultdict(lambda:[0,0,0,0]); tot=[0,0]
g=0
for pos in open('uho.txt'):
    pos=pos.strip(); g+=1
    p=subprocess.run(['./shadow'],input=f'setoption name Hash value 64\nposition {pos}\ngo nodes 600000\nquit\n' if False else f'setoption name Hash value 64\nposition {pos}\ngo depth 16\nquit\n',capture_output=True,text=True)
    for l in p.stdout.splitlines():
        if not l.startswith('SH '): continue
        w=l.split(); d,cut,hi,n=map(int,w[1:5]); r=w[5:]
        tot[0]+=1; tot[1]+=n
        db='3-4' if d<5 else '5-7' if d<8 else '8+'
        for kind in (0,1):
            for s in range(6):
                x=r[kind*6+s]
                if x=='-': continue
                x=int(x)
                for m in (0,30,60,120,200):
                    if x>=m:
                        t=T[(kind,db,s,m)]; t[0]+=1; t[1]+=1-hi; t[2]+=n
print('nodes>=3:',tot)
print('kind depth short margin   n  fail-low%  subtree nodes share%')
for k in sorted(T):
    t=T[k]
    if t[0]>=100: print(('child','own')[k[0]],*k[1:],t[0],f'{100*t[1]/t[0]:.2f}',f'{100*t[2]/tot[1]:.2f}')
P
nice -n 19 taskset -c 4-7 python3 shadow.py
