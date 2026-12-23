import sys; sys.argv=['x']
from dt_sweep import *
import time
# whole little games: consecutive positions of bs_pos are not used; tables cleared between positions
T,inc=12000,120
soft=(T/20+inc)*1.07; hard=3*soft
e=E('./dt_probe',64); e.c('probedump'); e.u('probeok'); f=[]
for p in P[:48]:
    e.c('ucinewgame'); e.ready(); t=time.time(); e.c('position '+p); e.c(f'go wtime {T} btime {T} winc {inc} binc {inc}'); e.u('bestmove'); f.append((time.time()-t)*1000/soft)
f.sort(); print('time/soft: mean %.2f'%(sum(f)/len(f)),'p10 %.2f p50 %.2f p90 %.2f'%(f[4],f[24],f[43]),'hit hard',sum(x>2.95 for x in f),'of',len(f))
e.c('probedump'); print('\n'.join(l for l in e.u('probeok') if ' tm ' in l or 'asp:' in l or 'se:' in l))
