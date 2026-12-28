# roots of all phases; one search of 1M nodes each, a uniform sample of the static evals it used, deep values
import sys,random,os
from eng import *
k,K,N,cap=map(int,sys.argv[1:5]); lab=sys.argv[5]; mode=sys.argv[6] if len(sys.argv)>6 else 'lines'
if mode=='test':
    T=[l.rstrip().split(';') for l in open('test.txt')]; R=[(i,'position fen '+t[1],None) for i,t in enumerate(T)]
else:
    B=[' '.join(b.split()[:4]) for b in lines('book.epd')[:N]]
    R=[(i,b+' 0 1',[0,8,16,28,40,54,70,90][i//8%8]) for i,b in enumerate(B)]
e=Eng('./br-bin',64); f=f'{mode}{k}.txt'; meta=open(f'{mode}{k}.meta','w')
if os.path.exists(f): os.remove(f)
for i,b,pl in R[:N]:
    if i%K!=k: continue
    if pl is None: e.w('ucinewgame'); pos=b
    else:
        ms=[]; e.w('ucinewgame'); pos=f'position fen {b}'; bad=False
        for j in range(pl):
            m,s,_=e.go(pos,10000)
            if m in('0000','(none)') or s is None or abs(s)>900: bad=True; break
            ms.append(m); pos=f'position fen {b} moves '+' '.join(ms)
        if bad:
            ms=ms[:max(0,len(ms)-12)]; pos=f'position fen {b}'+(' moves '+' '.join(ms) if ms else '')
    e.w(f'brsample {cap}'); m,s,_=e.go(pos,1000000); e.until(f'brdump {f} {i}','brdump done'); meta.write(f'{i} {m} {s} {pos}\n'); meta.flush()
e.w('setoption name Hash value 4'); e.until(f'brlabel {f} {mode}{k}.lab {mode}{k}.bin {lab}','brlabel done'); e.quit(); print(k,'done')
