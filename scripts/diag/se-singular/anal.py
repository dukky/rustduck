import sys,collections
T=0;V=0;X=[0]*16;bud=0;n=0
cell={k:collections.defaultdict(lambda:[0,0,0,0,0,0,0]) for k in ("type","depth","se","out","slack","bound","d>=x type","type out","type tac","type gapb","pos")}
for l in open(sys.argv[1]):
    f=l.split()
    if f[0]=="R":
        n+=1;T+=int(f[5]);V+=int(f[7]);bud+=int(f[9])
        for i,x in enumerate(f[11:27]): X[i]+=int(x)
    elif f[0]=="E":
        d=dict(zip(f[1::2],f[2::2]))
        v,c,g=int(d["v"]),int(d["c"]),int(d["gap"]); o=d["out"]; dep=int(d["d"])
        db="7-8" if dep<9 else "9-10" if dep<11 else "11-12" if dep<13 else "13+"
        keys=dict(type=d["t"],depth=db,se=min(int(d["se"]),5),out=o,slack=max(-3,min(3,int(d["slack"]))),bound=d["bound"])
        keys["d>=x type"]=db+d["t"];keys["type out"]=d["t"]+o;keys["type tac"]=d["t"]+d["tac"]+d["chk"]
        keys["type gapb"]=d["t"]+("<-60" if g<-60 else "<-20" if g<-20 else "<=0" if g<=0 else "<20" if g<20 else "<60" if g<60 else ">=60")
        for k,vv in keys.items():
            a=cell[k][vv]; a[0]+=1;a[1]+=v;a[2]+=c;a[3]+=o=="S";a[4]+=o=="M";a[5]+=o=="N"; a[6]+=int(d["r"])
print("pos",n,"nodes",T,"verify %.1f%%"%(100*V/T),"over-budget nodes",bud)
print("nodes outside verification by SE on path:"," ".join("%d:%.1f%%"%(i,100*x/T) for i,x in enumerate(X) if x>T/2000))
for k,t in cell.items():
    if k=="pos": continue
    print("--",k,"| events, verify% of all nodes, mean v, TTchild% (nested, not additive), S%, M%, N%, child cut%")
    for vv,a in sorted(t.items(),key=lambda x:str(x[0])):
        print("%8s %7d %5.2f%% %7.0f %6.1f%%  %3.0f %3.0f %3.0f %3.0f"%(vv,a[0],100*a[1]/T,a[1]/a[0],100*a[2]/T,*(100*x/a[0] for x in a[3:])))
