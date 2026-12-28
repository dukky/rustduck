# step 1b: one fresh search per opening line (k plies of 3,000-node self-play past the book), nodes sampled by age of the search
import subprocess,random,os,sys
k,K,N,NODES=map(int,sys.argv[1:5]); random.seed(12281); B=[l.split(';')[0].strip() for l in open(os.path.expanduser('~/agent/UHO_Lichess_4852_v1.epd')) if l.strip()]
random.shuffle(B); f=f'fv{k}.txt'
if os.path.exists(f): os.remove(f)
def eng(b,env):
    p=subprocess.Popen([b],stdin=-1,stdout=-1,text=True,env={**os.environ,**env}); return p,lambda s:(p.stdin.write(s+'\n'),p.stdin.flush())
def go(p,w,pos,n):
    w(pos); w(f'go nodes {n}')
    while not (l:=p.stdout.readline()).startswith('bestmove'): pass
    return l.split()[1]
q,qw=eng('./main-bin',{}); p,w=eng('./ls3-bin',{'LSLOG':f,'LSSTAT':'1'}); w('setoption name Hash value 64'); size=[]; r=random.Random(7+k)
for i in range(4000+k,4000+N,K):
    ms=[]; base=' '.join(B[i].split()[:4])+' 0 1'; ok=True
    for j in range(r.choice([0,8,16,24,36,50])):
        m=go(q,qw,f'position fen {base}'+(' moves '+' '.join(ms) if ms else ''),3000)
        if m in('(none)','0000'): ok=False; break
        ms.append(m)
    if not ok: continue
    w('ucinewgame'); go(p,w,f'position fen {base}'+(' moves '+' '.join(ms) if ms else ''),NODES); w('lsflush'); w('isready')
    while p.stdout.readline().strip()!='readyok': pass
    size.append((os.path.getsize(f),i))
w('quit'); p.wait(); qw('quit'); out=open(f'f{k}.txt','w'); pos=0; j=0; c={}
for l in open(f):
    while pos>=size[j][0]: j+=1
    pos+=len(l); a,b=l.split('|',1); d=a.split()[2]; c[d]=c.get(d,0)+1; out.write(f'{a} {size[j][1]}|{b}')
print(k,sorted(c.items(),key=lambda x:int(x[0])))
