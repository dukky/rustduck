# nodes to reach depth D (single search, cleared) per switch, paired by position: geometric mean ratios and growth per ply
import json,subprocess,sys
eng,pos,out,k,n,D,lim=sys.argv[1:4]+[int(x) for x in sys.argv[4:8]]
A=['Hash=256','StaleIirGap=5','BlankIirDepth=9','RootLmrDeep=1','PvRaisedDepth=4','EasyRefuteMoves=8','FalseAlarmMalusPct=100','TtCutCreditPct=100','ConfAllLmrDepth=9','BlankIidDepth=9']
E={}
for a in A:
    p=E[a]=subprocess.Popen([eng],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
    p.stdin.write('setoption name Hash value 256\n'); o,v=a.split('='); p.stdin.write(f'setoption name {o} value {v}\n')
with open(out,'w') as f:
  for i,l in enumerate(open(pos)):
    if i%n!=k: continue
    q=json.loads(l)
    for a,p in E.items():
        p.stdin.write(f"ucinewgame\nposition fen {q['f']} moves {q['m']}\ngo depth {D} nodes {lim}\n"); d={}
        for t in p.stdout:
            if t.startswith('info depth'):
                w=t.split(); d[int(w[2])]=int(w[w.index('nodes')+1])
            elif t.startswith('bestmove'): break
        f.write(json.dumps(dict(i=i,a=a,d=d))+'\n'); f.flush()
