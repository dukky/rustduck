import collections,re,sys
D=collections.defaultdict(dict); N=60*2*30000; E=('instructions','cycles','branch-misses')
for l in open('cmp.txt'):
    w,e,n,s=l.split(None,3); s=s.split('] ',1)[1].strip(); D[s][w,e]=D[s].get((w,e),0)+int(n)
mine=lambda s:'rel::' in s or 'nnue' in s
O={(w,e):sum(d.get((w,e),0) for s,d in D.items() if not mine(s)) for w in 'ab' for e in E}
A={(w,e):sum(d.get((w,e),0) for s,d in D.items()) for w in 'ab' for e in E}
# what is outside the net's code is the same work: its samples set the scale; figures an update
unit={'instructions':4461/.556,'cycles':2300/.556,'branch-misses':25}
k={(w,e):unit[e]/A['a',e]*(O['a',e]/O[w,e]) for w in 'ab' for e in E}
print('all, b over a:',{e:f"{100*(A['b',e]*k['b',e]/(A['a',e]*k['a',e])-1):+.1f}%" for e in E})
R=[([d.get(('b',e),0)*k['b',e]-d.get(('a',e),0)*k['a',e] for e in E],s) for s,d in D.items()]
for v,s in sorted(R,key=lambda r:-abs(r[0][0])-abs(r[0][1]))[:int(sys.argv[1]) if len(sys.argv)>1 else 9]: print(f'{v[0]:+8.0f} instr {v[1]:+8.0f} cycles {v[2]:+6.2f} misses  {s[:90]}')
