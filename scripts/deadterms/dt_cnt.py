import sys; lim=sys.argv[1]; n=int(sys.argv[2]); sys.argv=['x']
from dt_sweep import *
e=E('./dt_probe',64); e.c('probedump'); e.u('probeok')
for p in P[:n]: e.go(p,lim)
e.c('probedump'); print('\n'.join(e.u('probeok')))
