import sys,json,time; sys.path.insert(0,'.'); from uci import E
exe,hash_,nodes,first,n=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4]),int(sys.argv[5]); th=int(sys.argv[6]) if len(sys.argv)>6 else 1
G=json.load(open('games60.json')); tot={}; e=E(exe,{'Hash':hash_,'Threads':th}); e.w('scan'); D=[]; N=0;T=time.time()
for g in G[first:first+n]:
    e.new()
    for i,(s,v,d,t) in enumerate(g['info']):
        if s!=g['rs']: continue
        bm,inf=e.go(f"position fen {g['fen']} moves "+' '.join(g['uci'][:i]),f'nodes {nodes}')
        if inf: D.append(inf[-1]['depth'])
        N+=nodes
    e.w('scan'); l=[x for x in e.until('info string scan eval') if 'scan' in x]
    for x in l[:-1]: print(x.strip())
    for kv in l[-1].split()[3:]:
        k,v=kv.split('='); tot[k]=max(tot.get(k,0),int(v)) if k=='max_ply' else tot.get(k,0)+int(v)
print('hash',hash_,'searches',len(D),'mean depth %.2f'%(sum(D)/len(D)),'s %.0f'%(time.time()-T))
print(' '.join(f'{k}={v}' for k,v in tot.items()))
