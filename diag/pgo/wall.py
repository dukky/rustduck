# wall.py PLAIN PGO BLOCKS CPU OUT.json [path,...] | wall.py rep OUT.json : interleaved wall-clock time per node, see RULE.txt
import sys,os,json,random,math,subprocess,tempfile,shutil,time,statistics as S
P=[l.strip() for l in open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'pos.txt')) if l.strip()]
ENV={'default':{},'avx2':{'RUSTDUCK_NO_AVX512':'1','RUSTDUCK_NO_VNNI':'1'}}
def tcrit(df): z=1.959964; return z+(z**3+z)/(4*df)+(5*z**5+16*z**3+3*z)/(96*df**2)+(3*z**7+19*z**5+17*z**3-15*z)/(384*df**3)
def go(p,f):
    p.stdin.write('ucinewgame\nposition fen '+f+'\nisready\n'); p.stdin.flush()
    while not p.stdout.readline().startswith('readyok'): pass
    t=time.perf_counter(); p.stdin.write('go nodes 100000\n'); p.stdin.flush(); n=0
    while True:
        l=p.stdout.readline(); assert l,'engine died'
        if ' nodes ' in l: n=int(l.split(' nodes ')[1].split()[0])
        if l.startswith('bestmove'): return [n,time.perf_counter()-t,l.split()[1]]
def block(bins,env,third,cpu):
    with tempfile.TemporaryDirectory(dir='.') as d:
        E={}
        for i,n in enumerate(random.sample(list(bins),len(bins))):
            c=os.path.abspath(f'{d}/run{i}'); shutil.copy(bins[n],c)
            E[n]=subprocess.Popen(['taskset','-c',cpu,c],stdin=-1,stdout=-1,text=True,env={**os.environ,**env})
            E[n].stdin.write('setoption name Hash value 16\nbench 9\n'); E[n].stdin.flush()
            while ' nps' not in E[n].stdout.readline(): pass
        out={}
        for k in random.sample(range(third,len(P),3),len(P)//3):
            r={n:go(E[n],P[k]) for n in random.sample(list(E),len(E))}; out[k]=r
            assert len({(v[0],v[2]) for v in r.values()})==1,('tree differs',P[k],r)
        for e in E.values(): e.stdin.write('quit\n'); e.stdin.close(); e.wait()
    return out
def rep(D):
    for path,d in D.items():
        T=lambda r,n:100*math.log(r[n][1]/r[n][0]); B=len(d); nps=S.median(r['plain'][0]/r['plain'][1] for b in d for r in b.values())
        s=f'{path}: {B} blocks, plain {nps/1e3:.0f}k nps'
        for n in('dup','pgo'):
            v=[S.median(T(r,n)-(T(r,'plain') if n=='dup' else (T(r,'plain')+T(r,'dup'))/2) for r in b.values()) for b in d]
            h=tcrit(B-1)*S.stdev(v)/B**.5; m=S.mean(v); s+=f' | {n} {m:+.2f} [{m-h:+.2f}, {m+h:+.2f}]'
            if n=='dup': s+=' VALID' if abs(m)+h<1 else ' INVALID'
        print(s,flush=True)
if sys.argv[1]=='rep': rep(json.load(open(sys.argv[2]))); sys.exit()
plain,pgo,B,cpu,out=sys.argv[1:6]; paths=sys.argv[6].split(',') if len(sys.argv)>6 else ['default']
D={p:[] for p in paths}; limit=time.time()+float(os.environ.get('LIMIT_MIN','40'))*60
for k in range(int(B)):
    if time.time()>limit: print('time limit after',k,'blocks'); break
    for p in paths: D[p].append(block({'plain':plain,'dup':plain,'pgo':pgo},ENV[p],k%3,cpu))
    json.dump(D,open(out,'w'))
rep(D)
