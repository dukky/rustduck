import json,sys,glob,numpy as np
rows=[json.loads(l) for f in sorted(glob.glob(sys.argv[1]+'/out*.jsonl')) for l in open(f)]
P=lambda x:1/(1+np.exp(-np.clip(x,-3000,3000)/300)); rng=np.random.default_rng(3)
arms=list(rows[0]['R']); g=np.array([r['line'] for r in rows])
L={a:np.array([0. if not r['J'] else 100*(P(max(v for v in r['J'].values() if v is not None))-P(r['J'][r['R'][a]] if r['J'][r['R'][a]] is not None else 0)) for r in rows]) for a in arms}
def boots(g):
    u,i=np.unique(g,return_inverse=True); n=len(u); return i,[np.bincount(rng.integers(0,n,n),minlength=n) for _ in range(2000)]
def ci(x,g):
    i,W=boots(g); s=np.bincount(i,x); c=np.bincount(i); b=[(w@s)/(w@c) for w in W]; return '%+.3f [%+.3f,%+.3f]'%(x.mean(),*np.percentile(b,[2.5,97.5]))
wr=(L['Aother']+L['Arnd']+L['Aalt'])/3
for n,x in(('A - n150',L['A']-L['n150']),('Amild - n150',L['Amild']-L['n150']),('A - wrong plans(3)',L['A']-wr),('A - Arnd',L['A']-L['Arnd']),('A - Aalt',L['A']-L['Aalt']),('B2 - B2other',L['B2']-L['B2other']),('mean A,Amild',(L['A']+L['Amild'])/2-L['base']),('mean B0,B0m,B2,B2m',(L['B0']+L['B0mild']+L['B2']+L['B2mild'])/4-L['base']),('mean wrong plans',wr-L['base']),('n150 - wrong',L['n150']-wr)): print(n,ci(x,g))
hit=lambda a:np.array([100.*(r['R'][a]==r['deep'][0][1:]) for r in rows])
for a in('A','Amild','Arnd','n150','n400'): print('deep move',a,ci(hit(a)-hit('base'),g))
N=[int(r['plans']['2me'][-1].split()[1]) for r in rows]; M=[int(r['plans']['0me'][-1].split()[1]) for r in rows]; print('plan nodes d2',np.mean(N),'qs',np.mean(M))
ml={}
for f in glob.glob(sys.argv[1]+'/mild*.jsonl'):
    for l in open(f): r=json.loads(l); ml[r['line'],r['stage']]=r
if ml:
    keep=[(r,ml[r['line'],r['stage']]) for r in rows if (r['line'],r['stage']) in ml]; gg=np.array([r['line'] for r,_ in keep])
    def lo(r,m,mv):
        J={k:v for k,v in m['J'].items() if v is not None}
        return 0. if not J else 100*(P(max(J.values()))-P(J[mv]))
    T={a:np.array([lo(r,m,r['R'][a]) for r,m in keep]) for a in arms}; T.update({a:np.array([lo(r,m,m['R'][a]) for r,m in keep]) for a in('Mrnd','Malt','Mother')})
    w3=(T['Mrnd']+T['Malt']+T['Mother'])/3
    for h,k in(('all',gg>=0),('held out',gg>=200)):
        print('mild control,',h,k.sum())
        for a in('Mrnd','Malt','Mother','Amild','B0mild','B2mild','A','n150'): print('  ',a,ci((T[a]-T['base'])[k],gg[k]),'- wrong mild',ci((T[a]-w3)[k],gg[k]),'- n150',ci((T[a]-T['n150'])[k],gg[k]))
