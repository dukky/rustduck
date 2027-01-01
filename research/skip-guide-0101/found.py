# found.py : what the engine's own search makes of the moves: found = its reduced search of the move beats alpha
from forms import *; from head_marks import marks
D,W=view(sys.argv[1]); f=D['first']>0; t=D['truth']>0; hi=D['n_high']>0
for nm,c in(('searched',[0]),('move count',[1]),('futility',[2]),('SEE quiet',[3]),('SEE capture',[4])):
    for a,b in((1,1),(2,3),(4,8)):
        s=np.isin(D['code'],c)&(D['n_depth']>=a)&(D['n_depth']<=b)
        if s.sum()>500: print(f'{nm:12} depth {a}-{b} rows {s.sum():8} matter {t[s].mean()*100:5.2f}% confirmed {(t&f)[s].mean()*100:5.2f}% false at a bad node {(f&~hi)[s].mean()*100:5.2f}% found at a good node but not mattering {(f&~t&hi)[s].mean()*100:5.2f}% cost {D["cost"][s].clip(1,3000).mean():.2f}')
z,wo=marks(D); q=D['game']%5==0; E={k:v[q] for k,v in D.items()}; report2(E,(z+wo)[q],W); z,wo=marks(D,'plain.txt'); report2(E,(z+wo)[q],W)
