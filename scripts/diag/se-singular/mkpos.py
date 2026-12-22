# one middlegame position per self-play game (UHO start, 4k nodes/move), abs score < 300
import sys, random, json
from lib import Eng
n=int(sys.argv[1]); out=sys.argv[2]
random.seed(22121)
book=[l.split(";")[0].strip() for l in open("UHO_Lichess_4852_v1.epd")]
random.shuffle(book)
e=Eng("./diag",hash=16); f=open(out,"w"); k=0
for b in book:
    if k>=n: break
    fen=" ".join(b.split()[:4])+" 0 1"; tgt=random.randint(4,70); mv=[]; ok=True; e.send("ucinewgame")
    for i in range(tgt):
        r=e.go(f"fen {fen}"+(" moves "+" ".join(mv) if mv else ""),"nodes 4000",new=False)
        if r["move"]=="0000" or abs(r.get("score",9999))>300: ok=False;break
        mv.append(r["move"])
    if not ok: continue
    f.write(json.dumps(dict(i=k,pos=f"fen {fen}"+(" moves "+" ".join(mv) if mv else ""),ply=tgt))+"\n"); f.flush(); k+=1
e.close()
