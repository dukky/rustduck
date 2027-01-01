# mates.py ENGINE "opts" ... : nodes until a mate score first shows, on late positions of our games where the engine with the guide off finds one within 200,000 nodes
import subprocess,sys,math
P=[l.rstrip('\n').split(';') for l in open('pos.txt')]; P=[p[4] for p in sorted(P,key=lambda p:-abs(int(p[3])))[:200]]
def run(o):
    p=subprocess.Popen(['nice','-10',sys.argv[1]],stdin=-1,stdout=-1,text=True); w=lambda s:(p.stdin.write(s+'\n'),p.stdin.flush()); [w(f'setoption name {a.split("=")[0]} value {a.split("=")[1]}') for a in o.split()]; r=[]
    for f in P:
        w(f'ucinewgame\nposition fen {f}\ngo nodes 200000'); n=None
        while not (l:=p.stdout.readline()).startswith('bestmove'):
            if n is None and ' mate ' in l and ' nodes ' in l: n=int(l.split(' nodes ')[1].split()[0])
        r.append(n)
    w('quit'); return r
B=run('Guide=0'); I=[i for i,x in enumerate(B) if x]; print('mates',len(I),'mean nodes off',sum(B[i] for i in I)/len(I))
for o in sys.argv[2:]:
    R=run(o); x=[math.log((R[i] or 200000)/B[i]) for i in I]; m=sum(x)/len(x); s=(sum((y-m)**2 for y in x)/len(x)/len(x))**.5; print(o,f'nodes x{math.exp(m):.2f} [{math.exp(m-2*s):.2f}, {math.exp(m+2*s):.2f}], not found {sum(R[i] is None for i in I)}, over 5 times as many {sum(y>1.6 for y in x)}')
