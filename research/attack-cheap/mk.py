import numpy as np,sys
W=np.fromfile('attack-measure/net/rel.bin',dtype=np.int8,offset=16).reshape(-1,512).astype(np.float64)
U=np.load('U.npy').astype(float)+1; w=U/U.sum()
def out(n,X): np.rint(X).astype('<i2').tofile(f'{n}.rel'); E=X-W; print(n,'weighted rms error',np.sqrt((E**2).mean(1)@w),'mean',abs(w@E).mean())
if 'id' in sys.argv: out('id',W)
for u in (2,4,8,16):
    if f'u{u}' in sys.argv: out(f'u{u}',np.clip(np.rint(W/u),-128//u if u>8 else -127//u,127//u)*u)
def q4(x,s): return np.clip(np.rint(x/s),-8,7)*s
if 'c4' in sys.argv: # a step for each column, 16 levels
    best=np.full(512,np.inf); S=np.zeros(512)
    for s in range(3,19):
        e=w@((q4(W,s)-W)**2); m=e<best; best[m]=e[m]; S[m]=s
    print('steps',np.bincount(S.astype(int))); np.save('S.npy',S); out('c4',q4(W,S))
if 'zero' in sys.argv: out('zero',W*0)
