# classes.py fork_*.log: what the +1 buys per node, by class, with a bootstrap over root positions.
import sys,random
ev=[]
for fi,fn in enumerate(sys.argv[1:]):
    F={};L={};C={};open_=[]
    for l in open(fn):
        f=l.split()
        if f[0]=="F": F[f[1]]=dict(zip(f[3::2],f[4::2])); open_.append((f[1]," ".join(f[3:]),int(f[2])))
        elif f[0]=="L": L.setdefault((f[1],f[2]),(f[3],dict(zip(f[4::2],f[5::2]))))
        elif f[0]=="C": C[(f[1],f[2])]=f[3]
        elif f[0]=="E":
            for o in open_[::-1]:
                if l.startswith("E "+o[1]+" out ") :
                    d=dict(zip(f[1::2],f[2::2])); F[o[0]].update(gap=int(d["gap"]),out=d["out"],v=int(d["v"])); open_.remove(o); break
    for k,d in F.items():
        a,b=L.get((k,"dup")),L.get((k,"noext"))
        if a and b and a[0]=="S" and "gap" in d:
            ev.append(dict(root=(fi,k.split(".")[0]),t=d["t"],d=int(d["d"]),se=int(d["se"]),quiet=d["tac"]=="0" and d["chk"]=="0",gap=d["gap"],m=2*int(d["d"]),
              saved=int(a[1]["c"])-int(b[1]["c"]),flip=a[1]["hi"]!=b[1]["hi"],rt=C[(k,"dup")]!=C.get((k,"noext"))))
print("extended events with a matched gap:",len(ev))
random.seed(1); roots=sorted({e["root"] for e in ev})
by={r:[e for e in ev if e["root"]==r] for r in roots}
def show(name,sel):
    def r(es): 
        s=sum(e["saved"] for e in es); f=sum(e["flip"] for e in es); return f,s
    es=[e for e in ev if sel(e)]; f,s=r(es)
    B=[]
    for _ in range(1000):
        x=[e for q in random.choices(roots,k=len(roots)) for e in by[q] if sel(e)]; ff,ss=r(x)
        if ss>0: B.append(1000*ff/ss)
    B.sort()
    print("%-38s n %4d nodes spent on +1 %8d flips %3d (%4.1f%%) flips/1000 nodes %.3f [%.3f, %.3f] root changes %d"%(name,len(es),s,f,100*f/max(1,len(es)),1000*f/max(1,s),B[25],B[-25],sum(e["rt"] for e in es)))
c=lambda e:e["t"]!="P"
show("PV",lambda e:not c(e)); show("non-PV",c)
for lo,hi in((0,20),(20,60),(60,9999)): show(f"non-PV gap {lo}-{hi}",lambda e:c(e) and lo<e["gap"]<=hi)
for lo,hi in((0,20),(20,60),(60,9999)): show(f"PV gap {lo}-{hi}",lambda e:not c(e) and lo<e["gap"]<=hi)
rp=lambda e:e["t"]=="C" and e["d"]>=9 and e["se"]>0 and e["quiet"] and e["gap"]<=e["m"]
show("cut, d>=9 (all)",lambda e:e["t"]=="C" and e["d"]>=9)
show("se-repeat-cut's class",rp); show("other cut d>=9",lambda e:e["t"]=="C" and e["d"]>=9 and not rp(e))
for lo,hi in((7,8),(9,10),(11,12),(13,99)): show(f"non-PV depth {lo}-{hi}",lambda e:c(e) and lo<=e["d"]<=hi)
for lo,hi in((0,0),(1,2),(3,99)): show(f"non-PV se {lo}-{hi}",lambda e:c(e) and lo<=e["se"]<=hi)
