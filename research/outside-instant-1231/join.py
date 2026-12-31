# How many column products does a sum of signed columns need to count "the same piece has fact A and fact B"?
# Sketch: column j holds sum_i k_j(s_i) over pieces with fact A, column j' the same for B, k = +-1 per square. The product's mean is the count.
import numpy as np
r=np.random.default_rng(0)
for nA,nB in((4,4),(8,10)):
    for M in(64,128,256,512):
        e=[]
        for t in range(4000):
            sq=r.permutation(64); J=r.integers(0,3); A=sq[:nA]; B=np.r_[A[:J],sq[nA:nA+nB-J]]
            k=r.choice([-1.,1.],(M,64)); e.append((k[:,A].sum(1)*k[:,B].sum(1)).mean()-J)
        print(f'{nA} and {nB} facts, {M:3} products: error of the count {np.std(e):.2f}')
