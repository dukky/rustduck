# copy band 2 (s4 numbering) of ctl-s1 into all four bands: same eval under kb16m-s4 and kb16m-q4
import os
d=os.path.expanduser('~/rustduck-data/'); b=open(d+'l5-games/ctl-s1.bin','rb').read()
n=16*768*1536*2
open(d+'q4-games/diag/rep.bin','wb').write(b[2*n:3*n]*4+b[4*n:])
