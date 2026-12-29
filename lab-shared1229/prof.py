# prof.py BIN "Opt=v,.." ... : ns a node by function, over 40 searches of 100 ms, for each option set
import sys,subprocess,time,collections
from eng import *
b,*sets=sys.argv[1:]; P=[l.rstrip().split(';')[1] for l in open('pos2b.txt')][::97][:40]; T={}
for o in sets:
    e=Eng('./'+b,[('Hash',64),('Threads',8)]+[x.split('=') for x in o.split(',') if x]); e.go(P[0],'depth 8')
    q=subprocess.Popen(['sudo','perf','record','-e','cpu-clock','-F','1999','-o','/tmp/st.perf','-p',str(e.p.pid)],stdout=-3,stderr=-3); time.sleep(1.5); n=0; t=0
    for p in P:
        e.new(); e.w('position '+p); e.w('go movetime 100')
        while not (l:=e.p.stdout.readline()).startswith('bestmove'):
            if l.startswith('info nodes'): n+=int(l.split()[2])
    time.sleep(.2); e.quit(); q.wait()
    r=subprocess.run('sudo perf script -i /tmp/st.perf -F comm,ip,sym 2>/dev/null',shell=True,capture_output=True,text=True).stdout
    c=collections.Counter(' '.join(l.split()[2:])[:70] for l in r.splitlines()); T[o]={k:v*1e9/1999/n for k,v in c.items()}; print(o or 'lazy','nodes',n,'samples',sum(c.values()),'ns/node',sum(T[o].values()))
K=sorted(set().union(*T.values()),key=lambda k:-max(t.get(k,0) for t in T.values()))[:34]
for k in K: print(' '.join('%6.1f'%t.get(k,0) for t in T.values()),k)
