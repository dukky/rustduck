import gzip,sys
from collections import Counter
V={'n':3,'b':3,'r':5,'q':9}; c=Counter(); n=0
step=int(sys.argv[2])
with gzip.open(sys.argv[1],'rt') as f:
    def it():
        try:
            yield from f
        except EOFError: pass
    for i,l in enumerate(it()):
        if i%step: continue
        if l.count('|')<2: continue
        b=l.split('|')[0].split()[0]
        m=[0,0];q=[0,0];k=[0,0]
        for r,row in enumerate(b.split('/')):
            x=0
            for ch in row:
                if ch.isdigit(): x+=int(ch); continue
                s=ch.islower(); t=ch.lower()
                m[s]+=V.get(t,0); q[s]|=t=='q'
                if t=='k': k[s]=(7-r)*8+x
                x+=1
        n+=1
        for p in (0,1):
            s=k[p]^(56 if p else 0); fl=s&7; fl=fl if fl<4 else 7-fl
            c[int(q[1-p]),m[1-p],(s>>3)*4+fl]+=1
print(n)
for k,v in sorted(c.items()): print(*k,v)
