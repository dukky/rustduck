import sys; sys.path.insert(0,'wt-lmr/scripts/diag')
from feat import *
import glob
S={};runs={}
for f in sorted(glob.glob('data2/a.*.[wb]')):
    for l in open(f):
        t=l.split()
        k=(f,t[1]) if len(t)>1 else None
        if t[0]=='S' and len(t)==3+len(COLS): last=t; S[k]=[int(x) for x in t[3:]]
        elif t[0]=='A' and k in S: S[k]=S[k]+[0] if 0 else S[k]; runs.setdefault(k,{}).setdefault('arms',{})[int(t[2])]=int(t[3])
        elif t[0] in 'ICR' and len(t)>3:
            r=runs.setdefault(k,{}).setdefault(int(t[2]),dict(c={}))
            if t[0]=='I': r['ply']=int(t[3]); r['n0']=int(t[4])
            elif t[0]=='C': r['c'][int(t[3])]=(int(t[4]),int(t[5]),int(t[6]),int(t[7]),int(t[8]))
            else: r['R']=(int(t[3]),int(t[4]),t[5],int(t[6]))
rows=[]
for k,v in runs.items():
    if 0 in v and 1 in v and 'R' in v[0] and 'R' in v[1] and k in S and v[0]['R'][0]>0 and v[1]['R'][0]>0:
        s=dict(zip(COLS,S[k])); p=s['ply']; a,b=v[0],v[1]
        if s['r'] not in v['arms'] or 0 not in v['arms']: continue
        up=0
        while p-up in a['c'] and p-up in b['c'] and a['c'][p-up][0]!=b['c'][p-up][0]: up+=1
        rows.append(dict(game=k[0].split('.')[1],ply=p,depth=s['depth'],cut=s['cut'],pv=s['pv'],hi=v['arms'][0]>0,miss=v['arms'][0]>0 and v['arms'][s['r']]<=0,up=up,
          mv=a['R'][2]!=b['R'][2],ds=min(50,abs(a['R'][1]-b['R'][1])),dn=(b['R'][3]-a['R'][3]),
          node_nodes=(b['c'][p][4]-a['c'][p][4]) if p in a['c'] and p in b['c'] else np.nan, tot=a['R'][3]-a['n0'],
          rn=sum(1 for i in [0])))
d=pd.DataFrame(rows); d['kind']=np.where(d.pv==1,'pv',np.where(d.cut==1,'cut','all'))
d['what']=np.where(d.miss,'miss',np.where(d.hi,'found anyway','control'))
d.to_pickle('impact.pkl')
g=d.groupby(['what','kind'])
print(pd.DataFrame(dict(n=g.size(),up0=g.up.apply(lambda x:(x==0).mean()),up1=g.up.apply(lambda x:(x==1).mean()),up2=g.up.apply(lambda x:(x==2).mean()),up3plus=g.up.apply(lambda x:(x>=3).mean()),move=g.mv.mean(),ds=g.ds.mean(),ds_se=g.ds.std()/g.size()**.5,ds5=g.ds.apply(lambda x:(x>=5).mean()),node_nodes=g.node_nodes.mean(),nn_med=g.node_nodes.median(),dn_med=g.dn.median(),dn_mean=g.dn.mean(),dn_se=g.dn.std()/g.size()**.5)).round(3).to_string())
