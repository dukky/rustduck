# identical searches? every info line but time/nps, and the best move, over game sequences and unrelated positions
import subprocess,sys,re,random
base,cand,logs=sys.argv[1],sys.argv[2],sys.argv[3].split(',')
pos=[]
for f in logs:
    pos+=[l.split(' | ')[0] for l in open(f) if ' | ' in l]
def run(exe):
    p=subprocess.Popen([exe],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    cmds=['uci','setoption name Hash value 64']
    random.seed(1)
    for i,x in enumerate(pos):
        if i and len(x)<len(pos[i-1]): cmds.append('ucinewgame')
        cmds+=['position '+x,'go nodes %d'%random.choice([5000,20000,60000])]
    out=p.communicate('\n'.join(cmds+['quit',''])) [0]
    return [re.sub(r' (time|nps) \d+','',l) for l in out.splitlines() if l.startswith(('info','bestmove'))]
from concurrent.futures import ThreadPoolExecutor
with ThreadPoolExecutor(2) as ex: a,b=ex.map(run,[base,cand])
bm=sum(l.startswith('bestmove') for l in a)
print(cand,'positions',len(pos),'searches',bm,'info lines',len(a),'IDENTICAL' if a==b else 'DIFFERENT')
assert bm==len(pos)
