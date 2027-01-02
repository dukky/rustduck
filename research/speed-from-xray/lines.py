# lines.py DATA BIN SYMBOLPART N: share of all samples by source line (innermost inlined) and by function
import subprocess,re,collections,sys
d,b,sym,n=sys.argv[1],sys.argv[2],sys.argv[3],int(sys.argv[4])
o=subprocess.run(['perf','script','-i',d,'-F','ip,sym'],capture_output=True,text=True).stdout
ips=[];tot=0
for l in o.splitlines():
    p=l.split(None,1)
    if len(p)<1: continue
    tot+=1
    if len(p)>1 and sym in p[1]: ips.append(int(p[0],16))
# address of the mapping: from nm
nm=subprocess.run(['nm','-C',b],capture_output=True,text=True).stdout
ad=[(int(x.split()[0],16),x.split(None,2)[2]) for x in nm.splitlines() if sym in x and x.split()[1] in 'tT']
so=subprocess.run(['perf','script','-i',d,'-F','ip,sym,symoff'],capture_output=True,text=True).stdout
C=collections.Counter()
for l in so.splitlines():
    m=re.match(r'\s*([0-9a-f]+)\s+(.*)\+0x([0-9a-f]+)',l)
    if m and sym in m[2]: C[(m[2],int(m[3],16))]+=1
base={nme:a for a,nme in ad}
A=collections.Counter()
for (s,off),c in C.items():
    a=base.get(s) or next((v for k,v in base.items() if s in k or k in s),None)
    if a is not None: A[a+off]+=c
q=subprocess.run(['addr2line','-i','-e',b],input='\n'.join(hex(a) for a in A),capture_output=True,text=True)
# one address at a time groups: use -a
q=subprocess.run(['addr2line','-a','-i','-e',b],input='\n'.join(hex(a) for a in A),capture_output=True,text=True).stdout
L=collections.Counter();cur=None;first=None
mine=None
for l in q.splitlines():
    if l.startswith('0x'): cur=int(l,16); got=False; continue
    f=l.split('/')[-1].split(' ')[0]
    if not got and '/src/' in l and '/rustc/' not in l and 'library/' not in l: L[f]+=A[cur]; got=True
print('samples',tot,'here',sum(A.values()),f'{100*sum(A.values())/tot:.2f}%')
for f,c in L.most_common(n): print(f'{100*c/tot:5.2f}% {f}')
