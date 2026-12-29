import json,random
r=random.Random(9);src=open('ana.py').read()
R={'koivisto-9.0','seer-2.8.0','velvet-8.1.1','titan-1.1.0','icarus-1.0','rubichess-20240817','halogen-16','obsidian-16.0','plentychess-8.0.0'}
cnt=json.load(open('counts.json'));o=[json.loads(l) for l in open('out.jsonl')];P=[json.loads(l) for l in open('pass3.jsonl')]
me=lambda a:sum(x for x,_ in a)/len(a);fo=lambda a:sum(x==.5 and k>=20 for x,k in a)/len(a)
for nm,ok in(('all',lambda p:True),('w100',lambda p:p in R)):
    g,s,l=[sum(v[i] for p,v in cnt.items() if ok(p)) for i in range(3)]
    for c in(0,1):
        f=(lambda v:max(0,v)) if c else (lambda v:v)
        a=[f(me(z['fresh'])-me(z['base'])) if 'fresh' in z else 0 for z in P if ok(z['opp'])]
        w=[f(.5*(fo(z['fresh'])-fo(z['base']))) if 'fresh' in z else 0 for z in o if z.get('kind')=='weak' and ok(z['opp'])]
        m=lambda v:sum(v)/len(v);b=sorted((m(r.choices(a,k=len(a)))*s+m(r.choices(w,k=len(w)))*l)/g/.00144 for _ in range(10000))
        print(nm,'clipped' if c else 'plain','sum %.2f [%.2f, %.2f]'%((m(a)*s+m(w)*l)/g/.00144,b[250],b[9749]))
    adj=0
n=k=a5=0
for x in open('games.jsonl'):
    x=json.loads(x)
    n+=x['r']==1;k+=x['r']==1 and x['term']=='adjudication' and x['pl'][-1][4]>5
print('wins',n,'adjudicated >5 pieces',k)
