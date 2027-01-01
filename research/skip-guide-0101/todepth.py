# todepth.py ENGINE DEPTH N "opts"... : nodes and time to a fixed depth against the switches off, by position (geometric means)
import subprocess,sys,time,math
eng,Dp,N=sys.argv[1],sys.argv[2],int(sys.argv[3]); P=[l.rstrip('\n').split(';')[4] for l in open('pos.txt')][9003::10][:N]; A=['LateSkip=0']+sys.argv[4:]; R={a:[] for a in A}
e=subprocess.Popen(['nice','-19',eng],stdin=-1,stdout=-1,text=True); w=lambda s:(e.stdin.write(s+'\n'),e.stdin.flush())
for f in P:
    for a in A:
        for x in a.split(): w('setoption name %s value %s'%tuple(x.split('=')))
        w(f'ucinewgame\nposition fen {f}\ngo depth {Dp}'); n=0; t=time.perf_counter()
        while not (l:=e.stdout.readline()).startswith('bestmove'):
            if ' nodes ' in l: n=int(l.split(' nodes ')[1].split()[0])
        R[a].append((n,time.perf_counter()-t))
w('quit')
for a in A[1:]:
    for j,nm in((0,'nodes'),(1,'time')):
        x=[math.log(q[j]/b[j]) for q,b in zip(R[a],R[A[0]]) if b[j]>0 and q[j]>0]; m=sum(x)/len(x); s=(sum((y-m)**2 for y in x)/len(x)/len(x))**.5; print(f'{a:20} {nm} to depth {Dp}: x{math.exp(m):.3f} [{math.exp(m-2*s):.3f}, {math.exp(m+2*s):.3f}]',end='  ')
    print(flush=True)
