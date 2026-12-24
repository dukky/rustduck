from mlp import *
import subprocess,os
f='par/a.4.w'
open(f,'w').write('M 0\n')
subprocess.run(['./probe-form'],input='setoption name Hash value 64\nsetoption name LmrForm value 4\nlmrprobe 3000 7\nposition startpos moves e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6\ngo nodes 200000\nposition fen r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N2N2/PP2BPPP/R1BQ1RK1 w - - 0 9\ngo nodes 200000\nquit\n',text=True,capture_output=True,env=dict(os.environ,LMRPROBE_OUT=f))
d=load('par/a'); d=d[(d.game==4)&(d.se.abs()<31000)].reset_index(drop=True); d['hist']=d.qh+d.ch
o=pickle.load(open('mlp2.pkl','rb')); h,seed,K,co,cols,m=[x for x in o if x[0]==12 and x[1]==1 and x[2]==2][0]
s=type('X',(),{})(); s.d=d
v=lin(s)@co+K*1024*m.predict(inp(d)[cols]); r=np.clip((v+512)//1024,0,d.depth-2)
print(len(d),'agree',(r==d.r).mean(),'within 1',(abs(r-d.r)<=1).mean()); bad=abs(r-d.r)>1; print(d[bad][['depth','idx','r','child','se','alpha','best','cb','cs','see','ttkind']].assign(o=r[bad]).head(8).to_string())
