# tree.py A B nodes : is the whole output (depth, score, move, nodes) the same on every position of pos200.txt?
import subprocess,sys
from threading import Thread
P=open('pos200.txt').read().split('\n')[:200]; N=sys.argv[3]; O={}
def run(b):
    i='setoption name Hash value 64\n'+''.join(f'ucinewgame\nposition fen {p}\ngo nodes {N}\n' for p in P)+'quit\n'
    o=subprocess.run(['nice','-10','./'+b],input=i,capture_output=True,text=True).stdout.split('bestmove')
    O[b]=[[' '.join(w for w in l.split(' time ')[0].split()) + (l.split(' pv ')[1] if ' pv ' in l else '') for l in x.split('\n')] for x in o]
t=[Thread(target=run,args=(b,)) for b in sys.argv[1:3]]; [x.start() for x in t]; [x.join() for x in t]
a,b=(O[x] for x in sys.argv[1:3]); print(sys.argv[1:4],len(a),len(b),'positions that differ:',sum(x!=y for x,y in zip(a,b))-0,'of',len(P))
