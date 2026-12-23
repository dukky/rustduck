"""Positions (FEN + move list) of big eval falls and of unconverted advantages. needs python-chess"""
import sys, json, chess; from pgnscan import games
base, inc = float(sys.argv[1]), float(sys.argv[2]); out=[]
for f in sys.argv[3:]:
    for gi,(h, ms) in enumerate(games(f)):
        b=chess.Board(h['FEN']); names=[h['White'],h['Black']]; R={'1-0':1,'0-1':0,'1/2-1/2':.5}[h['Result']]
        rows=[]; uci=[]; clk=[base+inc]*2
        for (mv,v,d,t) in ms:
            s=0 if b.turn else 1; fen=b.fen(); rows.append([s,v,d,t,clk[s],fen,len(uci),b.halfmove_clock]); clk[s]+=inc-t
            m=b.parse_san(mv); uci.append(m.uci()); b.push(m)
        for s in (0,1):
            nm='rd' if names[s].startswith('rust') else 'opp'; r=R if s==0 else 1-R
            e=[x for x in rows if x[0]==s and x[1] is not None]
            for a,c in zip(e,e[1:]):
                if abs(a[1])<4 and a[1]-c[1]>=1:
                    out.append(dict(kind='fall',eng=nm,r=r,before=a[1:5],after=c[1:5],fen0=h['FEN'],uci=uci[:c[6]],n_a=a[6],fen_a=a[5],fen_c=c[5],f=f[-22:],g=gi))
            if r<1 and e:
                k=max(e,key=lambda x:x[1])
                if k[1]>=2.5: out.append(dict(kind='unconv',eng=nm,r=r,peak=k[1:5],fen=k[5],hm=k[7],fen0=h['FEN'],uci=uci,n=k[6],end=b.fen(),term=h['Termination'],evs=[x[1] for x in e],f=f[-22:],g=gi))
json.dump(out,sys.stdout)
