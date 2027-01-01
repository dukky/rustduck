# diag.py FIRST LAST NODES RATE : ordinary searches with the logger of diag.patch (./diag) over pos.txt, 4 at a time; writes sd.0-3 and the game of each root
import subprocess,sys,os
from threading import Thread
a,b,n,rate=map(int,sys.argv[1:5]); P=[l.rstrip('\n').split(';') for l in open('pos.txt')][a:b]; W=4
def run(w):
    p=subprocess.Popen(['./diag'],stdin=-1,stdout=-1,text=True,env={**os.environ,'RUSTDUCK_SDUMP':f'sd.{w}','RUSTDUCK_SRATE':str(rate)})
    with open(f'roots.{w}','w') as r:
        p.stdin.write('setoption name Hash value 16\n')
        for i in range(w,len(P),W):
            p.stdin.write(f'ucinewgame\nposition fen {P[i][4]}\ngo nodes {n}\n'); p.stdin.flush()
            while not (l:=p.stdout.readline()).startswith('bestmove'):
                if not l: raise SystemExit('died')
            r.write(P[i][0]+'\n'); r.flush()
    p.stdin.write('quit\n'); p.stdin.flush(); p.wait()
Q=[Thread(target=run,args=(w,)) for w in range(W)]; [q.start() for q in Q]; [q.join() for q in Q]
