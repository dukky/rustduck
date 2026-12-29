#!/bin/bash
# after the verdict: where did quiet loss go up? same 40k positions, split by "sound capture available" (SEE) with the census engine
cd ~/agent-runs/captures; mkdir -p split; cd split; N="nice -n 10 taskset -c 4-7"; D=~/rustduck-data
S1=$(ls -d ~/agent-runs/net-night/a-s1/attempt-*/net.bin); S2=$(ls -d ~/agent-runs/net-night/a-s2/attempt-*/net.bin)
python3 - <<'P'
import os
D=os.path.expanduser('~/rustduck-data/'); H=os.path.expanduser('~/agent-runs/captures/')
P='PNBRQK??pnbrqk??'
for n,p in (('g19',D+'val-g19.bin'),('mar',D+'t80/val-t80-mar.bin'),('decq',H+'heldout-quiet.bin')):
    x=open(p,'rb').read(); k=len(x)//32//40000; o=[]; f=[]
    for i in range(40000):
        r=x[i*k*32:i*k*32+32]; o.append(r); occ=int.from_bytes(r[:8],'little'); b={}; m=0
        for s in range(64):
            if occ>>s&1: b[s]=P[r[8+m//2]>>(4*(m&1))&15]; m+=1
        rows=[]
        for y in range(7,-1,-1):
            t='';e=0
            for c in range(8):
                q=b.get(y*8+c)
                if q: t+=(str(e) if e else '')+q; e=0
                else: e+=1
            rows.append(t+(str(e) if e else ''))
        f.append('/'.join(rows)+(' w' if r[27]==0 else ' b')+' - - 0 1')
    open(n+'.bin','wb').write(b''.join(o)); open(n+'.fen','w').write('\n'.join(f)+'\n')
P
for n in g19 mar decq; do printf 'censusf %s\nquit\n' $PWD/$n.fen | $N ../bin/census | grep '^F' > $n.F
 for t in s1:$S1 s2:$S2 cap:$HOME/agent-runs/captures/run/net.bin; do $N ~/agent-runs/net-data/bin/nd-eval eval --net ${t#*:} --val $n.bin --buckets 8 --king-buckets kb64-a --threads 2 --dump $n.${t%%:*} > $n.${t%%:*}.log 2>&1; done; done
wc -l *.F; ls -la | head -30; tail -2 g19.s1.log; head -c 200 g19.s1 | xxd | head -4; head -3 g19.F
