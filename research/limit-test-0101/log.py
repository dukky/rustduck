# log.py FIRST LAST NODES RATE : decisions of the plain engine at positions FIRST..LAST-1 of pos.txt, logged with the oracle's truth (log.<proc>)
import subprocess,sys,os
from threading import Thread as Process
a,b,n,rate=map(int,sys.argv[1:5]); P=[l.rstrip('\n').split(';') for l in open('pos.txt')][a:b]; W=4
def run(w):
    p=subprocess.Popen(['./lt'],stdin=-1,stdout=-1,text=True,env={**os.environ,'RUSTDUCK_LTDUMP':f'log.{w}'})
    s=lambda x:(p.stdin.write(x+'\n'),p.stdin.flush())
    s('setoption name Hash value 16'); s(f'setoption name LtDump value {rate}')
    with open(f'log.{w}.roots','w') as r:
        for i in range(w,len(P),W):
            s(f'ucinewgame\nposition fen {P[i][4]}\ngo nodes {n}')
            while not (l:=p.stdout.readline()).startswith('bestmove'):
                if not l: raise SystemExit('died')
            r.write(P[i][0]+'\n')
    s('quit'); p.wait()
Q=[Process(target=run,args=(w,)) for w in range(W)]; [q.start() for q in Q]; [q.join() for q in Q]
