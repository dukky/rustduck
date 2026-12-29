import json,threading,queue,random
from play import *
def p3(e,x,g):
    own=[i for i,p in enumerate(g['pl']) if p[3] and p[2] is not None and p[4]>5];n,st=longest(g,1,1.0);j=own.index(st);us=chess.Board(g['pl'][st][0]).turn
    dead=sum(r==.5 for r,_ in x['A'])>=7;d=lambda k:sum(r==.5 for r,_ in many(e,after(*g['pl'][own[k]][:2]),8,g['id']+f'S{own[k]}',us,us))>=7
    lo,hi=(max(0,j-10),j+9) if dead else (j+9,len(own)-1)
    o=dict(id=x['id'],opp=x['opp'],dead=dead,loalive=(not dead) or not d(lo))
    if not o['loalive']: hi=lo
    elif not dead and not d(hi): o['never']=True; 
    while hi-lo>1:
        m=(lo+hi)//2
        if d(m):hi=m
        else:lo=m
    p=g['pl'][own[hi]];c=[]
    for m,v in alts(e,p,3):
        s=many(e,after(p[0],m),4,g['id']+'T'+m,us,us);c.append((sum(r for r,_ in s)/4,v,own[hi],m))
    o['c']=c;o['fen']=p[0];o['mv']=p[1]
    if c:
        y=max(c);o['pick']=y;o['fresh']=many(e,after(p[0],y[3]),16,g['id']+'U',us,us);o['base']=many(e,after(*p[:2]),16,g['id']+'V',us,us)
    return o
X={}
for l in open('out.jsonl'):
    x=json.loads(l)
    if x.get('kind')=='strong' and not x['won']:X[x['id']]=x
G=[g for g in map(json.loads,open('games.jsonl')) if g['id'] in X];random.Random(77).shuffle(G)
q=queue.Queue();[q.put(g) for g in G];out=open('pass3.jsonl','w');lk=threading.Lock()
def work():
    e=E()
    while 1:
        try:g=q.get_nowait()
        except queue.Empty:return
        try:o=p3(e,X[g['id']],g)
        except Exception as z:o=dict(id=g['id'],err=repr(z));e=E()
        with lk:out.write(json.dumps(o)+'\n');out.flush()
T=[threading.Thread(target=work) for _ in range(2)];[t.start() for t in T];[t.join() for t in T]
