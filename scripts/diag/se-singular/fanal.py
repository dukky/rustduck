import sys,collections,random,math
F={};L=collections.defaultdict(dict);C=collections.defaultdict(dict)
for l in open(sys.argv[1]):
    f=l.split()
    if f[0]=="F": F[f[1]]=dict(zip(f[3::2],f[4::2]))
    elif f[0]=="L":
        d=dict(zip(f[4::2],f[5::2])); d["out"]=f[3]; L[f[1]].setdefault(f[2],d)
    elif f[0]=="C": C[f[1]][f[2]]=(f[3],int(f[4]),int(f[5]))
w=lambda e:{7:1,8:1,9:.25,10:.25}.get(int(F[e]["d"]),1/12)
def cost(e,a):
    x=L[e].get(a)
    if not x: return None
    return int(x.get("n",0)) if x["out"]=="M" and "n" in x else int(x["c"])
E=[e for e in F if "dup" in C[e]]
print("events",len(E),"roots",len({e.split(".")[0] for e in E}))
bad=0
print("root move changed vs dup (share of events; root-clustered):")
for a in ("shallow","skip","noext","random"):
    k=[e for e in E if a in C[e]]
    fired=[e for e in k if C[e][a]!=C[e]["dup"]]
    ch=[e for e in k if C[e][a][0]!=C[e]["dup"][0]]
    print("  %-8s n %4d altered search %4d root move changed %3d = %.1f%% of altered"%(a,len(k),len(fired),len(ch),100*len(ch)/max(1,len(fired))))
def grp(name,key,sel,a):
    G=collections.defaultdict(list)
    for e in E:
        if sel(e) and L[e].get(a) and L[e].get("dup"): G[key(e)].append(e)
    print("--",name,"arm",a)
    for k,es in sorted(G.items(),key=lambda x:str(x[0])):
        cd=sum(cost(e,"dup") for e in es);ca=sum(cost(e,a) for e in es)
        fl=sum(L[e]["dup"].get("hi")!=L[e][a].get("hi") for e in es); fd=sum(L[e]["dup"]["out"]!=L[e][a]["out"] for e in es)
        rc=sum(C[e][a][0]!=C[e]["dup"][0] for e in es if a in C[e])
        print("  %-8s n %4d child nodes dup %9d arm %9d ratio %.2f gm %.2f | child side flips %3d (%.0f%%) verdict changed %3d (%.0f%%) root %2d"%(k,len(es),cd,ca,ca/max(1,cd),math.exp(sum(math.log((1+cost(e,a))/(1+cost(e,"dup"))) for e in es)/len(es)),fl,100*fl/len(es),fd,100*fd/len(es),rc))
S=lambda e:L[e].get("dup",{}).get("out")=="S"
db=lambda e:(lambda d:"07-8" if d<9 else "09-10" if d<11 else "11-12" if d<13 else "13+")(int(F[e]["d"]))
for a in ("noext",):
    grp("type",lambda e:F[e]["t"],S,a);grp("type depth",lambda e:F[e]["t"]+db(e),S,a)
    grp("type se",lambda e:F[e]["t"]+str(min(4,int(F[e]["se"]))),S,a)
    grp("type tac/chk",lambda e:F[e]["t"]+F[e]["tac"]+F[e]["chk"],S,a)
    grp("type slack",lambda e:F[e]["t"]+str(max(-3,min(0,int(F[e]["slack"])))),S,a)
al=lambda e:True
grp("verify shallow",lambda e:F[e]["t"]+db(e),al,"shallow")
