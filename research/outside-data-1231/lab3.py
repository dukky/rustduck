from lab import *
for p in ('~/rustduck-data/val-g19.bin','~/rustduck-data/valL1008.bin','~/rustduck-data/t80/pool7-1m.bin','~/rustduck-data/t80/t80-1m-raw.bin'):
    sc,res,pc,C,ocb,f=load(p); nb=np.r_[True,(pc[1:]>pc[:-1])|(res[1:]!=res[:-1])]; game=np.cumsum(nb)-1; T=C.sum(1)
    print('\n',p,'share <=2..10 pieces:',' '.join(f'{k}:{100*np.mean(pc<=k):.2f}%' for k in range(3,11)))
    if 'val' in p: L=np.bincount(game); print('  positions a game: median',np.median(L),'90%',np.percentile(L,90),'max',L.max(),'; share of all positions from the longest 10% of games',np.sort(L)[::-1][:len(L)//10].sum()/L.sum())
    W=C[:,:5].sum(1); B=C[:,5:].sum(1)
    for nm,j in (('KRvK',3),('KQvK',4)):
        w=(pc==3)&(C[:,j]==1); b=(pc==3)&(C[:,5+j]==1); m=w|b; r=np.where(w,res,1-res)[m]; s=np.where(w,sc,-sc)[m]
        if m.sum(): print(' ',nm,m.sum(),f'{100*m.mean():.3f}% of positions; result won {np.mean(r==1):.2f} drawn {np.mean(r==.5):.2f}; median score {np.median(s):.0f}, drawn ones {np.median(s[r==.5]) if (r==.5).any() else 0:.0f}',end='')
        if m.sum() and 'val' in p: g=game[m]; ug=np.unique(g); dr=np.array([ (r[g==x]==.5).any() for x in ug]); print(f'; games {len(ug)}, drawn {dr.sum()}, positions a won/drawn game {np.mean([ (g==x).sum() for x in ug[~dr]]):.0f}/{np.mean([(g==x).sum() for x in ug[dr]]) if dr.any() else 0:.0f}',end='')
        print()
    big=(np.abs(sc)>600)&(res==.5); print('  |score|>600 and drawn:',f'{100*big.mean():.2f}% of all; by pieces <=5 {100*(big&(pc<=5)).mean():.2f}%, 6-10 {100*(big&(pc>5)&(pc<=10)).mean():.2f}%, more {100*(big&(pc>10)).mean():.2f}%')
    p_=sg(sc/400); e=(p_-res)**2
    print('  share of all squared result error from pieces<=5:',round(e[pc<=5].sum()/e.sum(),3),' <=7:',round(e[pc<=7].sum()/e.sum(),3))
