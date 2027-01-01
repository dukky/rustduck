# log.py BIN OUT FIRST LAST STEP NODES RATE DEEP [Option=value ...] : decisions of the plain engine at positions FIRST..LAST (every STEP) of pos.txt
import subprocess,sys,os
b,out=sys.argv[1:3]; a,z,st,n,rate,deep=map(int,sys.argv[3:9])
P=[l.rstrip('\n').split(';') for l in open('pos.txt')][a:z:st]
p=subprocess.Popen(["nice","-10",b],stdin=-1,stdout=-1,text=True,env={**os.environ,'RUSTDUCK_LTDUMP':out})
s=lambda x:(p.stdin.write(x+'\n'),p.stdin.flush())
s('setoption name Hash value 16'); [s(f'setoption name {a.split("=")[0]} value {a.split("=")[1]}') for a in sys.argv[9:]]; s(f'setoption name LtDump value {rate}'); s(f'setoption name LtDeep value {deep}')
with open(out+'.r','w') as r:
    for q in P:
        s(f'ucinewgame\nposition fen {q[4]}\ngo nodes {n}')
        while not (l:=p.stdout.readline()).startswith('bestmove'):
            if not l: raise SystemExit('died')
        r.write(q[0]+'\n'); r.flush()
s('quit'); p.wait()
