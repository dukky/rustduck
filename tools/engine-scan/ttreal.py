"""Table use over whole saved games, nodes per move = time used in the game x NPS. usage: ttreal.py ENGINE HASH NPS GAME0 N"""
import sys,json; sys.path.insert(0,'.'); from uci import E
exe,h,nps,g0,n=sys.argv[1],int(sys.argv[2]),float(sys.argv[3]),int(sys.argv[4]),int(sys.argv[5])
G=json.load(open('games60.json')); e=E(exe,{'Hash':h}); e.w('scan'); e.until('info string scan'); T={}; N=S=0
for g in G[g0:g0+n]:
    e.new()
    for i,x in enumerate(g['info']):
        if x[0]!=g['rs']: continue
        k=max(1000,int(x[3]*nps)); N+=k; S+=1
        e.go(f"position fen {g['fen']} moves "+' '.join(g['uci'][:i]),f'nodes {k}')
    e.w('scan')
    for kv in e.until('info string scan')[-1].split()[3:]: a,b=kv.split('='); T[a]=T.get(a,0)+int(b)
f=T['fill_n']; hits=T['nm_hit']+T['qs_hit']; ev=T['st_evict_old']+T['st_evict_cur']; st=T['st_empty']+T['st_same']+ev
print(f'hash {h}: {n} games {S} moves, {N/S/1e6:.2f}M nodes a move; fill at end of search %: main {T["fill_main"]/f/10:.1f} qs {T["fill_qs"]/f/10:.1f} older {T["fill_old"]/f/10:.1f}')
print(f'  hits on older entries {100*T["hit_old_age"]/hits:.1f}% of hits; stores: empty {100*T["st_empty"]/st:.1f}% same key {100*T["st_same"]/st:.1f}% evict older {100*T["st_evict_old"]/st:.1f}% evict current {100*T["st_evict_cur"]/st:.1f}%')
for k in ('d1_3','d4_7','d8up'): print(f'  misses {k}: {T["miss_"+k]}, of them once stored and evicted {100*T["lost_"+k]/max(1,T["miss_"+k]):.2f}%, deep enough to use {100*T["lostcut_"+k]/max(1,T["miss_"+k]):.2f}%')
print('  same-key overwrites of an older entry > 4 plies deeper: %.2f%% of stores'%(100*T['st_same_old_deeper_4']/st),flush=True)
