import sys, numpy as np, re
from pathlib import Path
sys.path.insert(0,'../out-training/scripts'); import netref
DD=Path('../out-training/net/desc'); W=Path('desc'); W.mkdir(exist_ok=True)
for m in DD.glob('*.map'): (W/m.name).write_text(m.read_text())
def desc(name, base, **k):
    t=(DD/base).read_text()
    for a,b in k.get('sub',[]): 
        t2=re.sub(a,b,t,flags=re.M); assert t2!=t,a; t=t2
    p=W/(name+'.net'); p.write_text(t); return p
class N:
    def __init__(s, d, f):
        n=netref.Net(netref.Desc(d),f,trusted=True); s.n=n; d=n.d; s.d=d; h=d.columns
        rows=d.map.blocks*len(d.piece_row)
        s.P=np.frombuffer(n.data,dtype=np.int8 if n.size==1 else '<i2',count=rows*h,offset=n.at).reshape(rows,h)
        s.bias=np.array(n.bias,dtype=np.int32)
        s.rc=np.array(d.rel_columns,dtype=int)
        if d.rel_row: s.R=np.frombuffer(bytes(n.rows),dtype=np.int8 if n.rel_size==1 else '<i2').reshape(len(d.rel_row),len(s.rc))
        s.o=np.array(n.out,dtype=np.int64).reshape(d.outputs,2*h)
        s.L=[]
        for b in range(d.outputs):
            w,(b1,w2,b2,w3,b3)=n.small(b); s.L.append((np.array(w,dtype=np.float64),np.array(b1),np.array(w2).reshape(d.n2,d.n1),np.array(b2),np.array(w3),b3[0]))
    def ev(s,fen):
        d=s.d; board,stm=netref.parse_fen(fen); A=[]
        for side in (stm,1-stm):
            p,r=s.n.inputs(board,side)
            a=(s.P[p].sum(0,dtype=np.int32)<<s.n.shift)+s.bias
            if r: a[s.rc]+=s.R[r].sum(0,dtype=np.int32)
            A.append(np.clip(a,0,255).astype(np.int64))
        h=d.columns//2; b=min(max(len(board)-2,0)*d.outputs//32,d.outputs-1)
        x=np.concatenate([(a[:h]*a[h:]+256)>>9 for a in A]).astype(float)
        W,b1,w2,b2,w3,b3=s.L[b]; z=(x@W)/(255*255/512*64)+b1; sq=lambda v:np.clip(v,0,1)**2
        u=sq(z[:-1] if d.straight else z); o=b3+w3@sq(w2[:,:len(u)]@u+b2)
        if d.straight: o+=z[-1]
        lin=0
        if d.linear: c=np.concatenate(A); lin=int((c*c)@s.o[b]); lin=abs(lin)//255*(1 if lin>=0 else -1)
        return ((lin*s.n.out_scale[b]+s.n.out_bias[b])/(255*64)+o)*400
if __name__=='__main__':
    D='/Users/andreasholley/rustduck-data/'; T='../'
    A=[(r'^relations.*$','relations none')]
    nr=lambda m='kb64-a':A+([('kb64-a',m)] if m!='kb64-a' else [])
    nets={'old':(DD/'shipped.net',D+'kb64a-both/packed.bin'),'new':(DD/'h1024.net','../out-training/net/nnue.bin,../out-training/net/rel.bin')}
    for k,f,m in [('a-s1','a-games/a-s1','kb64-a'),('a-s2','s2-games/a-s2','kb64-a'),('ctl-s1','l5-games/ctl-s1','kb16m-s4'),('ctl-s2','s2-games/ctl-s2','kb16m-s4'),('q4-s1','q4-games/q4-s1','kb16m-q4'),('q4-s2','s2-games/q4-s2','kb16m-q4'),('l5-s1','l5-games/l5-s1','kb64-l5'),('mix-s1','net-mix/mix-s1','kb64-a'),('mix-s2','net-mix/mix-s2','kb64-a')]:
        nets[k]=(desc(k,'rel512c.net',sub=nr(m)),D+f+'.bin')
    nets['rel512c']=(DD/'rel512c.net',T+'rf/rel512c.bin'); nets['rel256c']=(DD/'rel256c.net',T+'rf/rel256c.bin'); nets['rel256']=(DD/'rel256c.net',T+'rf/rel256.bin')
    H=[(r'columns    1536','columns    1024'),('0-1535','0-1023'),('0-255 768-1023','0-255 512-767')]
    nets['h1024-rel512c']=(desc('h1',"rel512c.net",sub=H),T+'h1024/h1024-rel512c.bin')
    nets['h1024-rel256c']=(desc('h2',"rel256c.net",sub=[H[0],H[1],('0-127 768-895','0-127 512-639')]),T+'h1024/h1024-rel256c.bin')
    F=[l.strip() for l in open(sys.argv[1])]; out=sys.argv[2]; only=sys.argv[3:]; import os; os.makedirs(out,exist_ok=True)
    for k,(d,f) in nets.items():
        if only and k not in only: continue
        if os.path.exists(f'{out}/{k}.npy'): continue
        try: n=N(d,f)
        except Exception as e: print(k,'FAIL',repr(e)[:200]); continue
        v=np.array([n.ev(x) for x in F]); np.save(f'{out}/{k}.npy',v); print(k,n.n.known,v[:4].round(1),flush=True); del n
