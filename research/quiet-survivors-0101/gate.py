# gate.py : which cheap test, before the net is asked, keeps the survivors of pruned quiets? (logs of gate.patch in td/)
import collections,random
S=[]; gains=collections.defaultdict(lambda:0); seen=0
# kind root node depth top raw q qn t0 t2 move sem esc to_bad att piece known idx hist red verdict cut
for w in range(4):
    last=None; root=None; gains.clear(); rank=0
    for l in open(f'sd.{w}'):
        t=l.split()
        if t[0] not in 'LF' or len(t)!=22: continue
        if t[1]!=root: root=t[1]; gains.clear()
        if t[2]!=last: last=t[2]; rank=0
        d,top,q,t0,t2,sem,esc,bad,att,pc,known=int(t[3]),int(t[4]),int(t[6]),int(t[8]),int(t[9]),int(t[11]),int(t[12]),int(t[13]),int(t[14]),int(t[15]),int(t[16])
        g=gains[pc]
        S.append((d,sem,rank,esc,bad,att,g,known,int(t[18]),top>0 and q>0,t2 if d==1 else t0,t[0],w*10**6+int(root),t[2]))
        x=top-sem; gains[pc]=x if x>g else g-max(1,(g-x)//8)
        rank+=1
N=len(S); V=sum(s[9] for s in S); R=sum(s[9] and s[10] for s in S); nodes=len({(s[12],s[13]) for s in S})
print(N,'pruned moves in',nodes,'nodes; survivors',V,'right ones',R,'; value already known',sum(s[7] for s in S)/N)
def show(name,f):
    a=[s for s in S if f(s)]; e=sum(1-s[7] for s in a)
    print(f'{name:46s} asked {100*len(a)/N:5.1f}% ({len(a)/nodes:5.2f} a node, net {e/nodes:5.2f})  survivors kept {100*sum(s[9] for s in a)/V:5.1f}%  right ones {100*sum(s[9] and s[10] for s in a)/R:5.1f}%  of asked survive {100*sum(s[9] for s in a)/max(1,len(a)):.1f}%')
show('all',lambda s:1)
for g in (25,50,75,100,150): show(f'static above alpha-{g}',lambda s:s[1]>-g)
for n in (2,3,5): show(f'first {n} pruned',lambda s:s[2]<n)
show('value known',lambda s:s[7])
show('makes a threat or escapes',lambda s:s[5]>0 or (s[3] and not s[4]))
show('not onto a lesser attacker',lambda s:not s[4])
for m in (-60,-30,0,30): show(f'static + gain of piece-to > {m}',lambda s:s[1]+s[6]>m)
# a fitted table: cells of margin, threat class, rank, depth, gain; fitted on half the positions, read on the other half
b=lambda x,c:sum(x>y for y in c)
cell=lambda s:(s[0],b(s[1],(-150,-100,-70,-45,-25,-10,0,20,60)),min(s[5],3),s[3] and not s[4],s[4],b(s[6],(-20,0,20,50)),s[2]<3)
C=collections.defaultdict(lambda:[0,0])
for s in S:
    if s[12]%2: C[cell(s)][0]+=s[9] and s[10]; C[cell(s)][1]+=1
T=[s for s in S if not s[12]%2]; p=lambda s:(C[cell(s)][0]+.005)/(C[cell(s)][1]+1) if cell(s) in C else .005
T.sort(key=p,reverse=True); rr=sum(s[9] and s[10] for s in T); tn=len({(s[12],s[13]) for s in T})
for f in (.01,.02,.05,.1,.2): a=T[:int(f*len(T))]; print(f'fitted table, top {100*f:.0f}%: asked {len(a)/tn:.2f} a node, right ones {100*sum(s[9] and s[10] for s in a)/rr:.1f}%, of asked right {100*sum(s[9] and s[10] for s in a)/len(a):.1f}%')
