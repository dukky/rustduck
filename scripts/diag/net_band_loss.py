"""Loss per material band of net evals (nnue-trainer eval --dump) against a control's. Diagnostic; needs numpy.
VAL_DIR=<folder of val-g13.bin, val-g19.bin, val-t80-mar.bin> net_band_loss.py CONTROL ARM [ARM..]   (files dump/<NAME>-<set>)"""
import sys,os
import numpy as np
K=os.environ.get('VAL_DIR','.')+'/'
V=np.array([0,3,3,5,9,0,0,0]*2)
USE={'0-15':.199,'16-29':.249,'30-53':.399,'54+':.153}   # share of our search's evaluations, 24 Dec
sg=lambda x:1/(1+np.exp(-x/400.))
def load(v):
    a=np.fromfile(K+v+'.bin',np.uint8).reshape(-1,32);n=np.unpackbits(a[:,:8],axis=1).sum(1)
    nib=np.stack([a[:,8:24]&15,a[:,8:24]>>4],2).reshape(-1,32);npm=(V[nib]*(np.arange(32)[None]<n[:,None])).sum(1)
    sc=a[:,24:26].copy().view('<i2')[:,0].astype(float);b=a[:,27]==1
    return npm,.5*sg(np.where(b,-sc,sc))+.5*np.where(b,1-a[:,26]/2.,a[:,26]/2.)
for v in('val-g13','val-g19','val-t80-mar'):
    npm,t=load(v);L={x:(sg(np.fromfile('dump/%s-%s'%(x,v),'<f4').astype(float))-t)**2 for x in sys.argv[1:]}
    bl=np.arange(len(t))//2000;nb=bl.max()+1;W=np.random.default_rng(1).multinomial(nb,[1/nb]*nb,size=1000)
    B={'0-15':npm<16,'16-29':(npm>=16)&(npm<30),'30-53':(npm>=30)&(npm<54),'54+':npm>=54,'all':npm>=0};c=L[sys.argv[1]]
    print('\n'+v,'loss',{x:round(l.mean(),6) for x,l in L.items()})
    for x in sys.argv[2:]:
        d=L[x]-c;o=[];rw=0;rwb=0;cw=0
        for k,m in B.items():
            S=np.bincount(bl[m],d[m],nb);C=np.bincount(bl[m],minlength=nb);b=(W@S)/np.maximum(W@C,1);r=d[m].mean();c0=c[m].mean()
            o.append('%s %+.2f%% ±%.2f'%(k,100*r/c0,196*b.std()/c0))
            if k in USE: rw+=USE[k]*r;rwb=rwb+USE[k]*b;cw+=USE[k]*c0
        print('  %s against %s: '%(x,sys.argv[1])+' | '.join(o)+' | weighted by use %+.2f%% ±%.2f'%(100*rw/cw,196*rwb.std()/cw))
