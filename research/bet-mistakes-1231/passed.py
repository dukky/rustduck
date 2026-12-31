"""passed.py: passed pawns taken apart, on the exploratory turns (T) and the tree positions (R); after the fact."""
from load import *
def ex(f, t, W, c):
    a = np.bincount(c, W * t * ~f, 24); n = np.bincount(c, W * ~f, 24); r = np.divide(a, n, out=np.zeros(24), where=n > 0); return ((W * f * t).sum() - (W * f * r[c]).sum()) / (W * t).sum()
t=np.load("tree.npz",allow_pickle=True); Xt=t["X"]; yt=(t["a"]+t["b"])/2
ct=np.digitize(Xt[:,col["npm"]],[20,36,50])*6+np.digitize(np.abs(yt-.5),[.08,.22])*2+(Xt[:,col["captures"]]>=3)
S=~held
D={"T":(X[S],y[S],v[S],w[S],cell[S],opi[S]),"R":(Xt,yt,t["v"],np.ones(len(yt)),ct,np.unique(t["o"],return_inverse=True)[1])}
def go(name,fn):
    o=[]
    for k,(x,yy,vv,ww,cc,oo) in D.items():
        c=lambda n:x[:,col[n]]; f=fn(c); q=(vv-yy)**2; g=np.random.default_rng(2); Q=g.multinomial(oo.max()+1,np.ones(oo.max()+1)/(oo.max()+1),300); d=[ex(f,q,ww*z[oo],cc) for z in Q]
        o.append(f"{k} {100*(ww*f).sum()/ww.sum():.1f}% share {100*(ww*f*q).sum()/(ww*q).sum():.1f} exc {100*ex(f,q,ww,cc):+.1f}+-{196*np.std(d):.1f} bias {100*np.average((vv-yy)[f],weights=ww[f]):+.2f}")
    print(f"{name:32s}",*o,sep=" | ")
U=lambda c:c("u_passed")>0; Tt=lambda c:c("t_passed")>0; P=lambda c:U(c)|Tt(c)
go("any",P); go("only ours",lambda c:U(c)&~Tt(c)); go("only theirs",lambda c:~U(c)&Tt(c)); go("both",lambda c:U(c)&Tt(c))
far=lambda c:(c("u_passed_far")+c("t_passed_far"))>0; go("far",far); go("any, none far",lambda c:P(c)&~far(c)); go("ours far only",lambda c:(c("u_passed_far")>0)&(c("t_passed_far")==0)); go("theirs far only",lambda c:(c("t_passed_far")>0)&(c("u_passed_far")==0))
for a,b in ((0,13),(13,20),(20,36),(36,50),(50,99)): go(f"any, npm {a}-{b}",lambda c:P(c)&(c("npm")>=a)&(c("npm")<b))
go("far, queens on",lambda c:far(c)&(c("queens")>0)); go("far, no queens",lambda c:far(c)&(c("queens")==0))
bl=lambda c:(c("u_passed_blocked")+c("t_passed_blocked"))>0; go("blocked",bl); go("far, unblocked",lambda c:far(c)&~bl(c)); go("protected",lambda c:(c("u_passed_protected")+c("t_passed_protected"))>0)
un=lambda c:(c("exchange")+c("queen_for_pieces")+c("rook_for_two")+c("piece_for_pawns"))>0; go("two or more on one side",lambda c:(c("u_passed")>1)|(c("t_passed")>1)); go("uneven material & passer",lambda c:un(c)&P(c)); go("uneven, no passer",lambda c:un(c)&~P(c))
kr=lambda c:(c("u_king_ring_weak")>0)|(c("t_king_ring_weak")>0); go("king ring weak",kr); go("king ring weak, no passer",lambda c:kr(c)&~P(c)); go("passer, no weak ring",lambda c:~kr(c)&P(c)); go("both",lambda c:kr(c)&P(c))
