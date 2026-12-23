import sys; sys.argv=['x']
from dt_sweep import *
import time
for path in ['./dt_probe']:
    e=E(path,64)
    for fen in ['r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 0 1','6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1','r5rk/5p1p/5R2/4B3/8/8/7P/7K w - - 0 1','8/8/8/8/4k3/8/8/4KQ2 w - - 0 1','1k1r4/pp1b1R2/3q2pp/4p3/2B5/4Q3/PPP2B2/2K5 b - - 0 1','r2q1rk1/ppp2ppp/2n1bn2/2b1p3/3pP3/3P1NPP/PPPN1PB1/R1BQ1RK1 b - - 0 1']:
        e.c('probedump'); e.u('probeok')
        t=time.time(); r=e.go('fen '+fen,'depth 14'); t=time.time()-t
        e.c('probedump'); o=e.u('probeok'); print(r,round(t,2)); print('\n'.join(l for l in o if 'asp:' in l or 'mate dist' in l))
