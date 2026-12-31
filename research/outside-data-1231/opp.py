import chess,chess.pgn,re,sys,pickle,glob,os
B='LADDERS/'   # folder with the PGN files of the ladder runs
F=glob.glob(B+'fortress/art/*/all-games.pgn')+glob.glob(B+'rate11/52029845174/ccrl-ladder-results/all-games.pgn')+[B+'lad/ccrl-ladder-results/all-games.pgn']
out=[]
ev=re.compile(r'^([+-]?[\d.]+)/')
for f in F:
    fh=open(f,errors='replace')
    while (g:=chess.pgn.read_game(fh)):
        h=g.headers; w=h['White']=='rustduck'; r={'1-0':1.,'0-1':0.,'1/2-1/2':.5}.get(h['Result'])
        if r is None: continue
        r=r if w else 1-r; opp=h['Black'] if w else h['White']; b=g.board(); n=g; ours=None; rows=[]
        for ply in range(1,81):
            n=n.variations[0] if n.variations else None
            if n is None: break
            us=(b.turn==chess.WHITE)==w; b.push(n.move)
            m=ev.match((n.comments[0] if n.comments else ''))
            if us and m: ours=float(m[1])
            if us and ply in (29,30,39,40,49,50,59,60,79,80) and m:
                c=lambda t,u: len(b.pieces(t,u)); u=chess.WHITE if w else chess.BLACK; o=not u
                rows.append((ply,ours,[c(t,u) for t in range(1,6)],[c(t,o) for t in range(1,6)],len(list(b.legal_moves)),int(b.halfmove_clock),sum(1 for q in b.pieces(1,u) if (b.piece_type_at(q+(8 if w else -8))==1))))
        out.append((f.split('/')[-2 if 'art' in f else -3],h.get('Round'),opp,w,r,rows,int(h.get('PlyCount',0))))
    print(f,len(out),flush=True)
pickle.dump(out,open('opp.pkl','wb'))
