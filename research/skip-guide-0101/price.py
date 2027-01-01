# price.py ENGINE "opts" [NODES] [REPEATS] : CPU time a node against guide off, both run at once, on positions of our games
import subprocess,sys,time,resource,threading,os
eng,opts=sys.argv[1:3]; N=int(sys.argv[3]) if len(sys.argv)>3 else 200000; REP=int(sys.argv[4]) if len(sys.argv)>4 else 6
P=[l.rstrip('\n').split(';')[4] for l in open('pos.txt')][7::500]
def run(o,res):
    p=subprocess.Popen([eng],stdin=-1,stdout=-1,text=True); s=''.join(f'setoption name {a.split("=")[0]} value {a.split("=")[1]}\n' for a in o.split())+'setoption name Hash value 32\nisready\n'
    p.stdin.write(s); p.stdin.flush()
    while not p.stdout.readline().startswith('readyok'): pass
    cpu=lambda: sum(map(int,open(f'/proc/{p.pid}/stat').read().split()[13:15]))/100
    a=cpu(); n=0
    for f in P:
        p.stdin.write(f'ucinewgame\nposition fen {f}\ngo nodes {N}\n'); p.stdin.flush(); last=0
        while True:
            l=p.stdout.readline()
            if ' nodes ' in l: last=int(l.split(' nodes ')[1].split()[0])
            if l.startswith('bestmove'): break
        n+=N
    res.append((cpu()-a)/n); p.stdin.write('quit\n'); p.stdin.close(); p.wait()
r=[]
for k in range(REP):
    a,b=[],[]; t=[threading.Thread(target=run,args=x) for x in ((opts,a),('Guide=0',b))]; [x.start() for x in t]; [x.join() for x in t]; r.append(a[0]/b[0]); 
m=sum(r)/len(r); print(f'{opts}: time a node x{m:.3f} +- {1.96*(sum((x-m)**2 for x in r)/(len(r)-1)/len(r))**.5:.3f}  ({b[0]*1e6:.2f} us off)')
