# One process of the study: python3 fm_driver.py <part> <parts>
import subprocess,random,sys,json,time,os
part,parts=int(sys.argv[1]),int(sys.argv[2])
b=[l.split(';')[0].strip() for l in open('uho.epd') if l.strip()]
LINES=random.Random(41228).sample(b,800)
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
e=E('./fm'); KIND={'p':0,'n':1,'b':2,'r':3,'q':4,'k':5}
def line(pos,n1,n2,plies,extra=''):
    ms=[];sc=None
    for k in range(plies):
        m,s=e.go(pos+(' '+' '.join(ms) if ms else ''),n1 if k==0 else n2,new=k==0,extra=extra if k==0 else '')
        if k==0: sc=s
        if m in('(none)','0000'): break
        ms.append(m)
    return ms,sc
def board(fen):
    B={}
    for r,row in enumerate(fen.split()[0].split('/')):
        f=0
        for c in row:
            if c.isdigit(): f+=int(c)
            else: B['abcdefgh'[f]+str(8-r)]=c; f+=1
    return B
def play(B,m):
    c=B.pop(m[:2]); k=KIND[c.lower()]
    if k==5 and abs(ord(m[0])-ord(m[2]))==2:
        r=m[1]; a,z=('h','f') if m[2]=='g' else ('a','d'); B[z+r]=B.pop(a+r)
    if k==0 and m[0]!=m[2] and m[2:4] not in B: B.pop(m[2]+m[1],None)
    if len(m)>4: c=m[4].upper() if c.isupper() else m[4]
    cap=m[2:4] in B; B[m[2:4]]=c
    return str(k)+m,cap
def kinds(B,ms):
    B=dict(B); return [play(B,m) for m in ms]
def top(r,n=4):
    w={}
    for i,l in enumerate(x for x in r if x.startswith('fm ')):
        for m in l.split(']')[1].split(): w[m]=w.get(m,0)+1/(i+1)
    return sorted(w,key=lambda m:-w[m])[:n]
out=open(f'out{part}.jsonl','a'); done=set()
if os.path.getsize(out.name): done={json.loads(l)['line'] for l in open(out.name)}
STRONG,MILD=(30000,3072,1),(8000,1024,1)
prev={}
for li in range(part,800,parts):
    if li in done: continue
    fen0=' '.join(LINES[li].split()[:4])+' 0 1'; w0=fen0.split()[1]=='w'; ms=[]; e.cmd('plan clear'); e.w('ucinewgame')
    for ply in range(47):
        cur=f'fen {fen0}'+(' moves '+' '.join(ms) if ms else '')
        if ply in(6,26,46):
            base=cur; B=board(fen0)
            for m in ms: play(B,m)
            me,op='wb' if w0==(ply%2==0) else 'bw'
            t0=time.time()
            deep,sc=line(base,1500000,300000,9)
            if len(deep)>=5 and abs(sc)<=600:
                D=kinds(B,deep); rec=dict(line=li,stage=ply,sc=sc,pos=base,deep=[x[0] for x in D],caps=[x[1] for x in D])
                e.w('position '+base); legal=[l.split()[1] for l in e.cmd(f'fmfeat {me} 0') if l.startswith('ff') and l.split()[2]=='1']
                rest=[m[1:] for m in legal if m[1:]!=deep[0]]; alt=[]
                if rest:
                    alt,asc=line(base,500000,200000,7,extra=' searchmoves '+' '.join(rest)); rec['asc']=asc; alt=[x[0] for x in kinds(B,alt)]
                rec['alt']=alt; P={}
                for d in(0,2):
                    for s in(me,op):
                        e.w('ucinewgame'); e.w('position '+base); P[f'{d}{"me" if s==me else "op"}']=e.cmd(f'fmplan {s} 3 6 {d}')
                rec['plans']=P
                mine,theirs=rec['deep'][2::2],rec['deep'][1::2]
                rnd=random.Random(li*100+ply).sample(legal,min(4,len(legal)))
                pv=prev.get((ply,me),{})
                arms={'base':None,'A':(STRONG,mine,[]),'Amild':(MILD,mine,[]),'A1':(STRONG,rec['deep'][0::2],[]),'Aboth':(STRONG,mine,theirs),
                 'Aalt':(STRONG,alt[2::2],[]),'Aopp':(STRONG,[],theirs),'Aother':(STRONG,pv.get('mine',[]),[]),'Arnd':(STRONG,rnd,[]),
                 'B0':(STRONG,top(P['0me']),[]),'B0mild':(MILD,top(P['0me']),[]),'B2':(STRONG,top(P['2me']),[]),'B2mild':(MILD,top(P['2me']),[]),
                 'B2both':(STRONG,top(P['2me']),top(P['2op'])),'B2other':(STRONG,pv.get('b2',[]),[])}
                R={}
                for a,x in arms.items():
                    e.cmd('plan clear')
                    if x:
                        e.cmd('plan opt %d %d %d'%x[0])
                        for s,l in((me,x[1]),(op,x[2])):
                            if l: e.cmd(f'plan {s} '+' '.join(l))
                    R[a]=e.go(base,100000)[0]
                    if a=='base':
                        rec['ttline']=e.cmd('ttline')[0].split()[1:]; rec['feat']=[l[3:] for l in e.cmd(f'fmfeat {me} 2') if l.startswith('ff')]
                e.cmd('plan clear')
                for n in(150,200,400): R[f'n{n}']=e.go(base,n*1000)[0]
                prev[ply,me]=dict(mine=mine,b2=arms['B2'][1])
                J={}; S=set(R.values())
                if len(S)>1:
                    for m in sorted(S):
                        q=e.go(base+' '+m,1000000)[1]; J[m]=-q if q is not None else None
                rec['R']=R; rec['J']=J; rec['sec']=round(time.time()-t0,1); out.write(json.dumps(rec)+'\n'); out.flush()
            e.w('ucinewgame')
        m,s=e.go(cur,20000,new=False)
        if m in('(none)','0000') or s is None or abs(s)>900: break
        ms.append(m)
print('DONE',part)
