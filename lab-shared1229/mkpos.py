# mkpos.py SEED LINES OUT: three positions a line, from play at 8k nodes
import random,sys,os
from eng import *
seed,n,out=int(sys.argv[1]),int(sys.argv[2]),sys.argv[3]
B=[l.split(';')[0].strip() for l in open(os.path.expanduser('~/smp/UHO_Lichess_4852_v1.epd')) if l.strip()]
random.Random(1228).shuffle(B); B=B[seed*5000:seed*5000+n]
def job(i,f):
    def r(e):
        base='fen '+' '.join(f.split()[:4])+' 0 1'; ms=[]; o=[]; e.new()
        for k in range(45):
            p=base+(' moves '+' '.join(ms) if ms else ''); m,s,*_=e.go(p,'nodes 8000')
            if m in('(none)','0000') or abs(s)>600: break
            if k in(6,22,44): o.append(f'{i};{p}')
            ms.append(m)
        return o
    return r
R=pool([(0,job(i,f)) for i,f in enumerate(B)],8,lambda:Eng('./main-bin',[('Hash',16)]))
open(out,'w').write('\n'.join(l for r in R for l in r)+'\n')
