# sampled search events: lines [lo,hi) of the shuffled book, 16 plies of self-play at 25k nodes a move
import subprocess,random,os,sys
k,K,N=map(int,sys.argv[1:4]); random.seed(12281); B=[l.split(';')[0].strip() for l in open(os.path.expanduser('~/agent/UHO_Lichess_4852_v1.epd')) if l.strip()]
random.shuffle(B); f=f'ev{k}.txt'
if os.path.exists(f): os.remove(f)
p=subprocess.Popen(['./ls-bin'],stdin=-1,stdout=-1,text=True,env={**os.environ,'LSLOG':f}); w=lambda s:(p.stdin.write(s+'\n'),p.stdin.flush()); w('setoption name Hash value 16'); size=[]; tot=0
for i in range(k,N,K):
    ms=[]; w('ucinewgame'); base=' '.join(B[i].split()[:4])+' 0 1'
    for j in range(16):
        w(f'position fen {base}'+(' moves '+' '.join(ms) if ms else '')); w('go nodes 25000'); n=0
        while not (l:=p.stdout.readline()).startswith('bestmove'):
            t=l.split()
            if 'nodes' in t: n=int(t[t.index('nodes')+1])
        tot+=n
        if l.split()[1] in('(none)','0000'): break
        ms.append(l.split()[1])
    w('lsflush'); w('isready')
    while p.stdout.readline().strip()!='readyok': pass
    size.append((os.path.getsize(f),i))
w('quit'); p.wait(); out=open(f'e{k}.txt','w'); pos=0; j=0; c={}
for l in open(f):
    while pos>=size[j][0]: j+=1
    pos+=len(l); a,b=l.split(' ',1); h=b.split('|')[0].split(); q=(a,int(h[1])); c[q]=c.get(q,0)+1
    out.write(f'{l.split("|")[0]} {size[j][1]}|'+l.split('|',1)[1])
print(k,'nodes',tot,sorted(c.items()))
