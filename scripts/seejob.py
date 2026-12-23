# seejob.py <proc id> <games> <nodes> <outfile>: own self-play positions, one per game, then sampled probes.
import subprocess,sys,random,os
k,games,nodes,out=int(sys.argv[1]),int(sys.argv[2]),sys.argv[3],sys.argv[4]
E=os.path.abspath('target/release/rustduck'); tmp=f'{out}.games'
subprocess.run([E],input=f'datagen {tmp} {games} 3000 1 {88123000+k}\nquit\n',text=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
rnd=random.Random(k); G=[]; last=10**6
for l in open(tmp):
    fen=l.split(' | ')[0]; m=int(fen.split()[5])
    if m<last: G.append([])
    last=m; G[-1].append(fen)
os.remove(tmp); f=open(out,'w')
R=os.environ.get('RATES','0.001,0.002,0.012,0.002,0.003,0.003,0.01')
for i,g in enumerate(G):
    pid=k*1000+i
    p=subprocess.Popen([E],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,env={**os.environ,'DIAG':f'{R},{pid}'})
    p.stdin.write(f'setoption name Hash value 16\nposition fen {rnd.choice(g)}\ngo nodes {nodes}\n'); p.stdin.flush()
    for l in p.stdout:
        if l[:2]=='Z ': f.write(f'{pid} {l}')
        if l.startswith('bestmove'): break
    p.stdin.write('quit\n'); p.stdin.close(); p.wait(); f.flush()
