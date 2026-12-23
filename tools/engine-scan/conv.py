import sys,chess,random; sys.path.insert(0,'.'); from uci import E
random.seed(3); e=E('./base',{'Hash':16}); d=E('./base',{'Hash':16})
def rnd(pcs):
    while True:
        b=chess.Board(None); sq=random.sample(range(64),len(pcs))
        for p,s in zip(pcs,sq): b.set_piece_at(s,chess.Piece.from_symbol(p))
        b.turn=chess.WHITE
        if 'P' in pcs and any(chess.square_rank(s) in (0,7) for p,s in zip(pcs,sq) if p in 'Pp'): continue
        if b.is_valid(): return b
for name,p,N in (('KQK','KQk',10),('KRK','KRk',10),('KBNK','KBNk',12),('KBBK','KBBk',10),('KQKR','KQkr',12)):
    win=0;lens=[];fail=[]
    for g in range(N):
        b=rnd(p); 
        if name=='KBBK':
            q=[s for s in range(64) if b.piece_type_at(s)==chess.BISHOP]
            while (sum(divmod(q[0],8))^sum(divmod(q[1],8)))&1==0: b=rnd(p); q=[s for s in range(64) if b.piece_type_at(s)==chess.BISHOP]
        f=b.fen(); e.new(); d.new(); mv=[]
        while not b.is_game_over(claim_draw=False) and b.halfmove_clock<100 and not b.is_repetition(3):
            k=e if b.turn else d
            m,_=k.go(f'position fen {f}'+(' moves '+' '.join(mv) if mv else ''),'nodes 30000'); mv.append(m); b.push_uci(m)
        if b.is_checkmate(): win+=1; lens.append(len(mv)//2+1)
        else: fail.append(f)
    print(name,win,'/',N,'moves',lens,fail[:3])
# mates: shortest mate found?
M=[('r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4',1),('kbK5/pp6/1P6/8/8/8/8/R7 w - - 0 1',2),('8/8/8/8/8/5k2/4q3/7K b - - 0 1',1),('r5rk/5p1p/5R2/4B3/8/8/7P/7K w - - 0 1',3),('1k1r4/2p2ppp/8/8/Qb6/2R1Pn2/PP2KPPP/3r4 b - - 0 1',1),('8/8/8/8/1p1N4/1Bk1K3/3N4/b7 w - - 0 1',5)]
for f,n in M:
    e.new(); m,i=e.go('position fen '+f,'nodes 3000000'); s=i[-1]['score']; print(f,'expect mate in',n,'got',(30000-abs(s)+1)//2 if abs(s)>29000 else s,m, 'first at nodes',next((x['nodes'] for x in i if x['score']>29000),None))
