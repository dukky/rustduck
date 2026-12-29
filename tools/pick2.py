# pick2.py base_opts slot topk log... : topk of the last stage of each log, rechecked at 25,000 nodes on unseen positions
import sys
from multiprocessing import Pool
from pick import diff
from gp import load
if __name__=='__main__':
    b,slot,k=sys.argv[1],sys.argv[2],int(sys.argv[3]); B=load(2400,9999); A=load(0,2400); b0='' if b=='none' else b
    with Pool(4) as p:
        ra=diff(p,A,b0,25000); rb=diff(p,B,b0,25000)
        for f in sys.argv[4:]:
            X=sorted([l.split() for l in open(f)],key=lambda x:(-int(x[0]),float(x[1].split(',')[-1]))); Q=[]
            print(f,'formulas',len(X),'last stage',sum(x[0]=='3' for x in X),'base A %.3f'%(100*sum(ra)/len(ra)))
            for x in X[:k]:
                v=diff(p,B,(b0+';' if b0 else '')+slot+'='+x[2],25000,rb); a=float(x[1].split(',')[-1])-100*sum(ra)/len(ra)
                Q.append((a*2400/(2400+len(B))+v[0]*len(B)/(2400+len(B)),x[2])); print(f,'A %+.3f unseen %+.3f±%.3f'%(a,*v),x[2],flush=True)
            print('BEST',f,min(Q)[1],flush=True)
