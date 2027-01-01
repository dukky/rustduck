import numpy as np, add
def marks(D,f='full.txt'):
    Z=add.bins(D); L=[l.split() for l in open(f)]; z=np.int32(int(L[0][0]))
    for l in L[1:-1]: z=z+np.array(l[1:],np.int32)[add.idx(Z,l[0].split(',')[:-1])]
    return z/64, np.array(L[-1][1:],int)[((Z['d'].astype(int)*12+Z['p'])*5+Z['c'])*4+Z['E']]/64
