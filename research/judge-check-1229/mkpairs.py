D={}
for l in open('../oball.txt'):
    t=l.rstrip('\n').split('|'); D[t[0]]=(int(t[2]),float(t[3]),float(t[4]))
P=[l.split() for l in open('pairs.txt') if l[0]!='#']; F={}
for t,f,a,b in P: F.setdefault(f,[]).append((D[t][1],D[t][2],D[t][0],t,a,b))
k=0; rows=[]
for f,v in F.items():
    for e,c,g,t,a,b in sorted(v): rows.append((t,f,a,b,e,c,g,'XY'[k%2])); k+=1
open('elo.txt','w').writelines(' '.join(map(str,r))+'\n' for r in rows)
print('| OpenBench | family | change against base | Elo | games | half |\n|---|---|---|---:|---:|---|')
for t,f,a,b,e,c,g,h in rows: print(f'| {t} | {f} | {a} v {b} | {e:+.1f} ± {c:.1f} | {g:,} | {h} |')
import collections; print(len(rows), collections.Counter('neg' if r[4]<-5 else 'pos' if r[4]>5 else 'zero' for r in rows))
