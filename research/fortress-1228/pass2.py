import json,threading,queue
from play import *
def p2(e,x,g):
    us=chess.Board(g["pl"][x["c"][0][2]][0]).turn;ok={}
    for t in sorted({c[2] for c in x["c"]}):
        a=many(e,after(*g["pl"][t][:2]),8,g["id"]+f"P{t}",us,us);ok[t]=sum(r==.5 for r,_ in a)
    c=[c for c in x["c"] if ok[c[2]]>=7];o=dict(id=x["id"],opp=x["opp"],ok=ok)
    if c:
        y=max(c);p=g["pl"][y[2]];o["pick"]=y;o["fresh"]=many(e,after(p[0],y[3]),16,g["id"]+"Q",us,us);o["base"]=many(e,after(*p[:2]),16,g["id"]+"R",us,us)
    return o
X={}
for l in open("out.jsonl"):
    x=json.loads(l)
    if x.get("kind")=="strong" and not x["won"] and sum(r==.5 for r,_ in x["A"])>=7 and x.get("c"):X[x["id"]]=x
q=queue.Queue()
for l in open("games.jsonl"):
    g=json.loads(l)
    if g["id"] in X:q.put((X[g["id"]],g))
out=open("pass2.jsonl","w");lk=threading.Lock()
def work():
    e=E()
    while 1:
        try:x,g=q.get_nowait()
        except queue.Empty:return
        try:o=p2(e,x,g)
        except Exception as z:o=dict(id=x["id"],err=repr(z));e=E()
        with lk:out.write(json.dumps(o)+"\n");out.flush()
T=[threading.Thread(target=work) for _ in range(4)];[t.start() for t in T];[t.join() for t in T]
