# the old net (6294d947) as judge on the laptop: moves of the pairs main/prev and n-rel512c/n-as1 where they differ; lapP.py PART(0/1)
import sys,glob
from eng import Eng
part=int(sys.argv[1]); POS=[l.rstrip('\n').split(';')[4] for l in open('data/pos.txt')]; M={}
for a in('main','prev','n-rel512c','n-as1'):
    M[a]={}
    for f in glob.glob(f'data/out/{a}.*'):
        for l in open(f): i,m,_=l.split(); M[a][int(i)]=m
have={tuple(l.split()[:2]) for f in glob.glob('data/jud/P.*') for l in open(f)}
T=sorted({(i,M[x][i]) for a,b in(('main','prev'),('n-rel512c','n-as1')) for i in range(4250) if M[a][i]!=M[b][i] for x in(a,b)}); T=[t for t in T if (str(t[0]),t[1]) not in have and t[0]%2==part]
print(len(T),flush=True); e=Eng('bin/6294d947',{'Hash':64}); o=open(f'data/jud/P.9{part}','w')
for i,m in T:
    _,s,_=e.search(POS[i]+(' ' if ' moves ' in POS[i] else ' moves ')+m,1000000); o.write(f'{i} {m} {"nan" if s is None else -s} nan\n'); o.flush()
print('DONE')
