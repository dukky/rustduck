import json,subprocess,sys
eng,pos,out,k,n=sys.argv[1:4]+[int(x) for x in sys.argv[4:6]]
B=[100_000,300_000,1_000_000,3_000_000]
P=subprocess.Popen([eng],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
def w(s): P.stdin.write(s+'\n')
w('setoption name Hash value 256')
with open(out,'w') as o:
  for i,l in enumerate(open(pos)):
    if i%n!=k: continue
    q=json.loads(l)
    for b in B:
        w('ucinewgame'); w(f"position fen {q['f']} moves {q['m']}"); w(f'go nodes {b}')
        dep=None;sc=None;d=None
        for t in P.stdout:
            if t.startswith('info depth'):
                f=t.split(); dep=int(f[2]); sc=f[f.index('score')+1:f.index('score')+3]
            elif t.startswith('DIAG'): d=json.loads(t[5:])
            elif t.startswith('bestmove'): mv=t.split()[1]; break
        o.write(json.dumps(dict(i=i,b=b,dep=dep,sc=sc,mv=mv,d=d))+'\n'); o.flush()
