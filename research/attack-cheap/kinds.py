# zero one kind of relation at a time in net rows; loss on val-g13. Runs on the desktop, standard library only.
import subprocess,os,sys
os.chdir(os.path.expanduser('~/agent-runs/attack-cheap/held')); R=open('id.bin.rel','rb').read(); B=1024
def reach(k,s):
    f,r=s%8,s//8; n=0
    for t in range(64):
        df,dr=t%8-f,t//8-r; af,ar=abs(df),abs(dr); d=af==ar and af>0; l=(af==0)!=(ar==0)
        n+=bool({0:af==1 and dr==1 and 0<r<7,6:af==1 and dr==-1 and 0<r<7,1:af*ar==2,2:d,3:l,4:d or l,5:(d or l) and af<=1 and ar<=1}[k])
    return n
size=[[sum(reach(6 if c and k==0 else k,s) for s in range(64)) for k in range(6)] for c in range(2)]
start={};at=0
for c in range(2):
    for k in range(6): start[c,k]=at; at+=size[c][k]
assert at==7504
def zero(kinds,name):
    b=bytearray(R)
    for k,same,v in kinds: # attacker kind, victim of the same colour, victim kind; both colours of attackers
        for c in range(2):
            vic=((c if same else 1-c)*5+v)
            for q in range(start[c,k],start[c,k]+size[c][k]): o=(q*10+vic)*B; b[o:o+B]=bytes(B)
    open(name+'.bin.rel','wb').write(b)
    if not os.path.exists(name+'.bin'): os.symlink(os.path.realpath('base.bin'),name+'.bin')
def loss(name,val='g13'):
    o=subprocess.run(['nice','taskset','-c','9,11','./nnue-trainer','eval','--net',name+'.bin','--val',os.path.expanduser(f'~/rustduck-data/val-{val}.bin'),'--buckets','8','--king-buckets','kb64-a','--head','pairwise-skip','--rel','full','--rel-width','512','--threads','2'],capture_output=True,text=True).stdout
    return float(o.split('loss ')[1].split()[0])
P='PNBRQK'
if __name__=='__main__':
    print('all there',loss('id'),flush=True)
    zero([(k,s,v) for k in range(6) for s in(0,1) for v in range(5)],'kz'); print('none',loss('kz'),flush=True)
    for k in range(6):
        for s in(1,0):
            for v in range(5): zero([(k,s,v)],'kz'); print(P[k],'guards' if s else 'attacks',P[v],loss('kz'),flush=True)
