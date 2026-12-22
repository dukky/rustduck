# self-play at fixed nodes with the diag engine: play.py ENGINE BOOK DUMP SEED GAMES NODES EVERY
import subprocess,sys,random,os
e,book,dump,seed,games,nodes,every=sys.argv[1:8]
r=random.Random(int(seed));L=[l.split(';')[0].strip() for l in open(book) if l.strip()]
env=dict(os.environ,RUSTDUCK_DUMP=dump,RUSTDUCK_EVERY=every)
p=subprocess.Popen([e],stdin=-1,stdout=-1,text=True,env=env)
def w(s):p.stdin.write(s+'\n');p.stdin.flush()
w('setoption name Hash value 16')
for g in range(int(games)):
    f=' '.join(r.choice(L).split()[:4])+' 0 1';ms=[];w('ucinewgame')
    for ply in range(200):
        w(f'position fen {f}'+(' moves '+' '.join(ms) if ms else ''));w(f'go nodes {nodes}')
        while True:
            l=p.stdout.readline()
            if l.startswith('info') and ' score ' in l: sc=l
            if l.startswith('bestmove'):break
        m=l.split()[1]
        if m in('0000','(none)') or 'mate' in sc:break
        ms.append(m)
        if len(ms)>=12 and len(set(ms[-12:]))<=6:break
w('quit');print('\n'.join(x for x in p.stdout.read().splitlines() if 'DIAG' in x or 'Nodes' in x))
