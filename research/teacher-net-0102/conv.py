import numpy as np
r=lambda f:[float(l.rsplit("|",1)[1]) for l in open(f) if "|" in l]
a=np.array(r("apfen.out")); d=np.fromfile("dump/ap32h-s2","<f4").reshape(-1,2)[:,0]; print(len(a),np.corrcoef(a,d)[0,1],np.polyfit(a,d,1)); p=np.array(r("pieces.out")); print(len(p)); k=(a@d)/(a@a)
np.stack([p*k,0*p],1).astype("<f4").tofile("dump/pieces-s2")
