#!/bin/bash
# beside the games (fixed nodes, so load does not matter to them): repeat of the diagnosis with one number a node; truth file for the skip guide
cd ~/surv0101; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"
rm -rf srcd; cp -r src srcd; (cd srcd && patch -s -p1 < ../diag.patch && nice -19 cargo build -j2 --release 2>&1 | grep -E "^error|Finished"; cp target/release/rustduck ../diag); rm -rf srcd/target
rm -f sd.? roots.?; nice -19 python3 diag.py 3000 4500 25000 8; nice -19 python3 diagfit.py > diagfit2.txt
rm -rf td; mkdir td; cp diag diag.py pos.txt td/; cd td; nice -19 python3 diag.py 4500 5700 25000 24
python3 - <<'P'
import gzip
o=gzip.open('../pruned-truth.txt.gz','wt',9); n=0
for w in range(4):
    G=open(f'roots.{w}').read().split(); nodes={}; rows={}
    for l in open(f'sd.{w}'):
        t=l.split()
        if t[0]=='P' and len(t)>=9: nodes[t[1],t[2]]=(t[3],t[4],' '.join(t[5:]))
        elif t[0] in 'LF' and len(t)==16 and int(t[3])<=3: rows.setdefault((t[1],t[2]),{})[t[10]]=(t[0],t[11],t[4],t[6],t[12],t[8],t[9])
    for k,r in rows.items():
        if k not in nodes or int(k[0])>len(G): continue
        d,a,f=nodes[k]; n+=1
        o.write(f'N {G[int(k[0])-1]} {d} {a} {f}\n'+''.join(f'{m} {" ".join(v)}\n' for m,v in r.items()))
o.close(); print('nodes',n)
P
cd ..; rm -f sd.?; ls -la pruned-truth.txt.gz; echo TRUTH DONE
