import json,sys,collections
for e in ('rd','opp'):
    try: R=[json.loads(l) for l in open(f'sf_{e}.jsonl')]
    except: continue
    C=collections.Counter(); ex=collections.defaultdict(list)
    for r in R:
        a,m,c=r['sf_a']/100,r['sf_mv']/100,r['sf_c']/100; b,af=r['before'][0],r['after'][0]
        if a-m>=.7: k='our move lost it (SF)'
        elif abs(a-b)>abs(a-af) : k='eval before was wrong (SF agreed with later value)'
        elif abs(c-af)>abs(c-b): k='eval after wrong (transient)'
        else: k='later/both'
        C[k]+=1; ex[k].append(r)
    print(e,len(R),dict(C))
    k=ex['our move lost it (SF)']
    if k: print('  blunders: median depth',sorted(r['before'][1] for r in k)[len(k)//2],'time',sorted(r['before'][2] for r in k)[len(k)//2])
    for r in k[:12] if e=='rd' and len(sys.argv)>1 else []: print('  ',r['mv'],r['sf_bm'],r['sf_a'],r['sf_mv'],r['before'][:3],r['after'][:3],r['fen_a'])
    k=[r for r in R if abs(r['sf_a'])<15 and r['before'][0]>=1]; print('   ours>=+1 while SF within 0.15 of a draw:',len(k))
