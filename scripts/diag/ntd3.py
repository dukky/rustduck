import subprocess,random,re,math,sys
from concurrent.futures import ThreadPoolExecutor as T
b=[' '.join(l.split()[:4])+' 0 1' for l in open(__import__('os').path.expanduser('~/rustduck-data/local-kit/UHO_Lichess_4852_v1.epd')) if l.strip()]; random.Random(9).shuffle(b)
D,n=int(sys.argv[1]),int(sys.argv[2]); V=['0,0,0,5']+sys.argv[3:]
def run(v):
    o=''.join(f'setoption name {k} value {x}\n' for k,x in zip(('SkipEntryPlies','SkipEntryMargin','SkipEntryPlyMargin','SkipEntryMinDepth'),v.split(',')))
    i='uci\nsetoption name Hash value 64\n'+o+''.join(f'ucinewgame\nposition fen {x}\ngo depth {D}\n' for x in b[:n])+'quit\n'
    out=subprocess.run(['./eng-sce-tune'],input=i,text=True,capture_output=True).stdout; r=[];last=0
    for l in out.splitlines():
        m=re.search(r' nodes (\d+)',l)
        if m and l.startswith('info depth'): last=int(m[1])
        if l.startswith('bestmove'): r.append((last,l.split()[1]))
    return r
with T(3) as t: R=dict(zip(V,t.map(run,V)))
for v in V[1:]:
    r=[math.log(x[0]/y[0]) for x,y in zip(R[v],R[V[0]])]; m=sum(r)/n; se=(sum((x-m)**2 for x in r)/n/(n-1))**.5
    print('depth',D,v,'x%.3f [%.3f, %.3f]'%(math.exp(m),math.exp(m-1.96*se),math.exp(m+1.96*se)),'same move %.2f'%(sum(x[1]==y[1] for x,y in zip(R[v],R[V[0]]))/n),'today %.0fk'%(sum(x[0] for x in R[V[0]])/n/1000),flush=True)
