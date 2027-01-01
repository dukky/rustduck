import subprocess,os,sys
S='/private/tmp/claude-501/s/808620566713/scratchpad/'
E=S+'cheap-target/log/release/rustduck'
for g,start in enumerate(['e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6','d2d4 g8f6 c2c4 e7e6 b1c3 f8b4 e2e3 e8g8','e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6 e1g1 f8e7']):
    p=subprocess.Popen([E],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=open(S+f"stats{g}.txt","w"),text=True,env=dict(os.environ,PAWNLOG=S+f'pawn-game{g}.bin'))
    def w(s): p.stdin.write(s+'\n'); p.stdin.flush()
    w('setoption name Hash value 64'); w('ucinewgame'); mv=start.split()
    for _ in range(70):
        w('position startpos moves '+' '.join(mv)); w('go nodes 20000')
        while True:
            l=p.stdout.readline()
            if l.startswith('bestmove'): break
        m=l.split()[1]
        if m in('0000','(none)'): break
        mv.append(m)
    w('quit'); p.wait(); open(S+'positions.txt','a').write(''.join('position startpos moves '+' '.join(mv[:k])+'\n' for k in range(6,len(mv),4)))
