# positions: whole games of a neutral engine (6294d947, 10k nodes a move) from book lines; four a game, one in each quarter of its plies.
# usage: pos.py PART PARTS LINES > file ; line = id;line;ply;plies of the game;score white view;fen moves ...
import sys,random,os
from eng import Eng
part,parts,N=map(int,sys.argv[1:]); R=random.Random(1229)
B=[l.split(';')[0].strip() for l in open(os.path.expanduser('~/obworker/src/Client/Books/UHO_Lichess_4852_v1.epd')) if l.strip()]
L=R.sample(B,N); e=Eng('bin/6294d947',{'Hash':16})
o=open(f'pos_{part}.txt','a'); done={int(l.split(';')[0]) for l in open(f'pos_{part}.txt')}
for g in range(part,N,parts):
    if g in done: continue
    f=L[g].split(); base=' '.join(f[:4])+' 0 1'; white=f[1]=='w'; ms=[]; sc=[]; seen={}; w=d=0
    while len(ms)<300:
        m,s,_=e.search(base+(' moves '+' '.join(ms) if ms else ''),10000,new=not ms)
        if m in('(none)','0000'): break
        ms.append(m); sc.append(s if white==(len(ms)%2==1) else -s)
        w=w+1 if abs(s)>=600 else 0; d=d+1 if abs(s)<=10 and len(ms)>=60 else 0
        if w>=6 or d>=16: break
    n=len(ms); r=random.Random(g)
    if n<8: continue
    for q in range(4):
        k=r.randrange(q*n//4,(q+1)*n//4)
        o.write(f'{g};{k};{n};{sc[k]};{base}'+(' moves '+' '.join(ms[:k]) if k else '')+'\n')
    o.flush()
