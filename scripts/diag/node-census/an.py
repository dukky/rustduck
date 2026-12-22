import ast,sys
f=sys.argv[1]; T=float(sys.argv[2]) if len(sys.argv)>2 else 30e6
H={}
for l in open(f):
    if l.startswith('HP'):
        _,j,d,r=l.split(' ',3); H[int(j),int(d)]=ast.literal_eval(r)
for j in range(4):
    print('kind',j,'(0 quiet static,1 quiet learned,2 capture static)')
    for d in range(9):
        r=H[j,d]; c=sum(x[0] for x in r); 
        if not c: continue
        out=[]; 
        for lim in (.0005,.001,.002,.005,.01,.02):
            C=N=R=0;best=(0,0,0,None)
            for g,x in enumerate(r):
                C+=x[0];N+=x[1];R+=x[2]
                if C and R/C<=lim: best=(C,N,R,(g-19)*25)
            out.append(f'{lim*100:.2f}%: {best[1]/T*100:.1f}%@{best[3]}')
        print(d,f'cnt {c/1e6:.2f}M nodes {sum(x[1] for x in r)/T*100:.1f}% raise {sum(x[2] for x in r)/c*100:.2f}% inst {sum(x[3] for x in r)/c*100:.0f}% |',' '.join(out))
