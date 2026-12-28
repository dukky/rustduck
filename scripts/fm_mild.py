# One process of the study: python3 fm_driver.py <part> <parts>
import subprocess,random,sys,json,time,os
part,parts=int(sys.argv[1]),int(sys.argv[2])
#b=[l.split(';')[0].strip() for l in open('uho.epd') if l.strip()]
#LINES=random.Random(41228).sample(b,800)
class E:
    def __init__(s,exe,hash=64):
        s.p=subprocess.Popen([exe],stdin=-1,stdout=-1,text=True); s.w(f'setoption name Hash value {hash}')
    def w(s,x): s.p.stdin.write(x+'\n'); s.p.stdin.flush()
    def go(s,pos,n,new=True,extra=''):
        if new: s.w('ucinewgame')
        s.w('position '+pos); s.w(f'go nodes {n}{extra}'); sc=None
        while not (x:=s.p.stdout.readline()).startswith('bestmove'):
            assert x; t=x.split()
            if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t:
                i=t.index('score'); sc=int(t[i+2]) if t[i+1]=='cp' else (30000 if int(t[i+2])>0 else -30000)
        return x.split()[1],sc
    def cmd(s,x):
        s.w(x); r=[]
        while (l:=s.p.stdout.readline())!='fmok\n':
            assert l
            if l[:2] in('fm','ff','tt'): r.append(l.strip())
        return r
e=E('./fm'); prev={}; o=open(f'mild{part}.jsonl','w')
for l in open(f'out{part}.jsonl'):
    r=json.loads(l); me='wb'[(r['pos'].split()[2]=='b')^(r['stage']%2)]
    legal=[f.split()[0] for f in r['feat'] if f.split()[1]=='1']; mine=r['deep'][2::2]
    arms={'Mrnd':random.Random(r['line']*100+r['stage']).sample(legal,min(4,len(legal))),'Malt':r['alt'][2::2],'Mother':prev.get((r['stage'],me),[]),'Mcheck':mine}
    prev[r['stage'],me]=mine; J=dict(r['J']); R={}
    for a,m in arms.items():
        e.cmd('plan clear'); e.cmd('plan opt 8000 1024 1')
        if m: e.cmd(f'plan {me} '+' '.join(m))
        R[a]=e.go(r['pos'],100000)[0]
    e.cmd('plan clear')
    for m in sorted(set(R.values())|{r['R']['base']}):
        if m not in J and (J or len(set(R.values())|{r['R']['base']})>1):
            q=e.go(r['pos']+' '+m,1000000)[1]; J[m]=-q if q is not None else None
    o.write(json.dumps(dict(line=r['line'],stage=r['stage'],R=R,J=J))+'\n'); o.flush()
print('DONE',part)
