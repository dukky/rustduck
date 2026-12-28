# near-equal moves: what does a limited opponent answer to each, and what is the answer worth?
import sys,json
from eng import *
k,K,lo,hi=map(int,sys.argv[1:5]); B=lines('book.epd'); e=Eng('./main-bin',64); f=Eng('./main-bin',32); old=Eng('./old-bin',32); out=open(f'B{lo}_{k}.json','a')
def legal(pos):
    f.w(pos); f.w('divide 1'); f.w('isready'); r=[]
    while (l:=f.p.stdout.readline().strip())!='readyok':
        t=l.replace(':',' ').split()
        if len(t)==2 and 4<=len(t[0])<=5 and t[0][0] in 'abcdefgh' and t[0][1] in '12345678': r.append(t[0])
    return r
def cheap(pos,ms,n):
    'score of each move for the side to move at pos, n nodes each'
    r={}; f.w('ucinewgame')
    for m in ms: s=f.go(pos+' '+m,n)[1]; r[m]=-s if s is not None else 3000
    return r
for i in range(lo,hi):
    if i%K!=k: continue
    base='position fen '+' '.join(B[i].split()[:4])+' 0 1 moves'; pos=base; e.w('ucinewgame'); s=0
    for j in range([0,8,16,28,40,54,70,90][i//8%8]):
        m,s,_=e.go(pos if pos!=base else base[:-6],10000)
        if m in('0000','(none)') or s is None or abs(s)>900: break
        pos+=' '+m
    ms=legal(pos if pos!=base else base[:-6]); R=dict(i=i,pos=pos,legal=len(ms),c=[])
    if len(ms)>=2:
        ch=cheap(pos,ms,3000); t=sorted(ms,key=lambda m:-ch[m]); t=[m for m in t if ch[m]>=ch[t[0]]-80][:6]; J=[]
        for m in t:
            _,a,L=e.go(pos+' '+m,1000000,new=True); J.append((-a if a is not None else 3000 if ch[m]>=3000 else 0,m,L))
        J.sort(key=lambda x:-x[0]); R['A']=[(a,m) for a,m,_ in J]
        near=[x for x in J if x[0]>=J[0][0]-22][:4]
        if len(near)>=2 and abs(J[0][0])<600:
            for a,m,L in near:
                p=pos+' '+m; lr=legal(p)
                if not lr: continue
                b=f.go(p,1300000,new=True)[1]; q=cheap(p,lr,3000); an={}
                for nm,g,ns in(('n5',f,[4700,5000,5400,5900]),('n25',f,[23500,25000,27000,29500]),('n100',f,[94000,100000,108000,118000]),('o25',old,[25000,28000]),('o100',old,[95000,105000])):
                    an[nm]=[g.go(p,n,new=True)[0] for n in ns]
                val={}
                for x in {y for z in an.values() for y in z}|({L[-1][2]} if L else set()):
                    val[x]=[-(z if z is not None else 0) if (z:=h.go(p+' '+x,n,new=True)[1]) is not None else None for h,n in((e,600000),(f,800000))]
                R['c'].append(dict(m=m,A=a,B=-b,log=L,q=sorted(q.values(),reverse=True),qbest=max(q,key=q.get),an=an,val=val))
    out.write(json.dumps(R)+'\n'); out.flush()
for x in(e,f,old): x.quit()
print(k,'done')
