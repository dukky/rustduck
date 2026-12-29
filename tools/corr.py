# corr.py nodes games base slot out log... ; rules spread over the whole range of fitness: fitness on all positions, then games against main
import sys,os,subprocess,random
from multiprocessing import Pool
from check import job
from gp import load,base
if __name__=='__main__':
    n,g=int(sys.argv[1]),int(sys.argv[2]); b=sys.argv[3]; slot=sys.argv[4]; out=sys.argv[5]; S=[]
    X=[l.split() for f in sys.argv[6:] for l in open(f)]
    for h,k in ((2400,10),(600,5),(150,3)):
        x=sorted([x for x in X if int(x[0])==h],key=lambda x:float(x[1])); S+=[x[int(i*(len(x)-1)/max(1,k-1))] for i in range(k)] if x else []
    fin=[l.split()[2] for l in open('pick1.txt') if l.startswith('BEST')]
    L=[('off','')]+[(f'fin{i}',x) for i,x in enumerate(fin)]+[(f'c{i}',x[2]) for i,x in enumerate(S) if x[2] not in fin]
    T=load(0,9999); C=[T[i:i+50] for i in range(0,len(T),50)]; o=open(out,'w'); f={}
    with Pool(4) as p:
        for nm,r in L:
            q=b+(f';{slot}={r}' if r else ''); f[nm]=sum(p.map(job,[(q,c,n) for c in C],1),[])
    for i,(nm,r) in enumerate(L):
        q=b+(f';{slot}={r}' if r else '')
        subprocess.run(['bash','play.sh','co_'+nm,str(g//2),'4',str(500+i),str(n),q.replace(';',' ')])
        s=subprocess.run(['python3','score.py',f'co_{nm}.pgn'],capture_output=True,text=True).stdout.strip()
        a,u=f[nm][:2400],f[nm][2400:]; o.write(f'{nm} A {100*sum(a)/len(a):.3f} B {100*sum(u)/len(u):.3f} | {s} | {r}\n'); o.flush()
