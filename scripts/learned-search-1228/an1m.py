# reduced quiets: does the difference between two nets, at the node and after the move, find the big misses?
import re
t=open('an1.py').read(); i=t.index("    E,Pj,In,k=mk('e',Ap,B,True); bins.clear(); key"); t=t[:i].replace("return np.array(","global SEL; SEL=i; return np.array(")
t+=r"""    k=np.zeros(1); key=(d*20+red).astype(int); cost=np.array([n[key==i].mean() if (key==i).any() else 1 for i in range(key.max()+1)])[key]; tree=48e6*6
    b1=np.concatenate([np.loadtxt(f'deb{j}.txt') for j in range(6)])[SEL]; b0=np.concatenate([np.loadtxt(f'dea{j}.txt') for j in range(6)])[SEL]
    print('static mismatch %.2f%%'%(100*(abs(b0[:,0]-X[:,23])>1).mean()))
    D=b1-b0; dd=np.c_[D,abs(D),D[:,1]-D[:,0],b1[:,1]-al]; dd[gc>0,1]=0; sh=shuf(dd,key)
    def caught(y,frac):
        def h(p,i=None):
            i=np.arange(len(y)) if i is None else i; o=i[np.argsort(-(p[i]/cost[i]),kind='stable')]; t=tree*len(i)/len(y); cn=np.cumsum(ev[o]*n[o]); return np.interp(frac*t,cn,np.cumsum(ev[o]*y[o])/(ev[i]*y[i]).sum())
        return h
    for nm,y in(('miss of 50+ at full depth',f50),('two plies deeper',g50)):
        h=caught(y,.05); report(nm,y,g,B,{'base':(None,None),'+two nets':(None,dd),'+two nets, other move':(None,sh)},True,lambda p,b:f' | caught at 5% nodes {100*h(p):.1f}% gain '+ci(lambda i:h(p,i)-h(b,i),g,200))
"""
import sys; sys.argv=['x','M']; exec(t)
