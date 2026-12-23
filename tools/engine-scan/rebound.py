"""How often an eval fall of >= X is taken back, by level before the fall; and size of move-to-move eval noise."""
import sys,collections,statistics as st; from pgnscan import games
C=collections.Counter(); J=collections.defaultdict(list)
for f in sys.argv[1:]:
    for gi,(h,ms) in enumerate(games(f)):
        stm=1 if ' b ' in h['FEN'] else 0; names=[h['White'],h['Black']]
        for s in (0,1):
            nm='rd' if names[s].startswith('rust') else 'opp'
            e=[x[1] for i,x in enumerate(ms) if (i+stm)&1==s and x[1] is not None]
            for k in range(len(e)-3):
                a,b,c,d=e[k:k+4]
                lv='<-1' if a<-1 else '-1..1' if a<=1 else '>1'
                if abs(a)<4: 
                    C[nm,lv,'n']+=1; J[nm,lv].append(abs(a-2*b+c))
                    for th in (.5,1):
                        if a-b>=th:
                            C[nm,lv,th]+=1
                            if max(c,d)-b>=(a-b)/2: C[nm,lv,th,'back']+=1
                        if b-a>=th:
                            C[nm,lv,-th]+=1
                            if b-min(c,d)>=(b-a)/2: C[nm,lv,-th,'back']+=1
for nm in ('rd','opp'):
    for lv in ('<-1','-1..1','>1'):
        n=C[nm,lv,'n']; print(nm,lv,n,*['%s: %.2f%% (back %.0f%%)'%(('fall ' if t>0 else 'rise ')+str(abs(t)),100*C[nm,lv,t]/n,100*C[nm,lv,t,'back']/max(1,C[nm,lv,t])) for t in (.5,1,-.5,-1)],'median |2nd diff| %.2f'%st.median(J[nm,lv]))
