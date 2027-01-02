"""Paired block bootstrap. Reuse the same block draws for both seeds."""
import math, random, re, struct, sys
from pathlib import Path
d=Path(sys.argv[1]) if len(sys.argv)>1 else Path("tmp/fit/8388608")
arms=["base","lanes","pm-add","pm-cross"]
seeds=(1,2)
for s in seeds:
    skips=set()
    for a in arms:
        log=(d/f"{s}-{a}.log").read_text()
        assert "threads=2" in log and "0 decoder threads" in log and "epoch 1 lr" in log
        skips.add(re.search(r'dropped (\d+/\d+)',log)[1])
        if a!="base":
            assert float(re.search(r'at most (\S+) apart',log)[1])<1e-3
            rms=log.split("slopes, rms:")[1].splitlines()[0]
            assert all(0<float(x)<math.inf for x in rms.split() if x[0].isdigit())
    assert len(skips)==1
    print("seed",s,"same WDL skip counts",skips.pop())
wins=[]
for pool,n in (("V",1051838),("H",524288)):
    print(pool,"arm   seed   raw   scale   profiled")
    scores={}
    for a in arms:
        scores[a]=[]
        for seed in seeds:
            f=d/f"{seed}-{a}.{pool}"
            b=struct.unpack(f"<{(n+511)//512}d",f.read_bytes())
            assert all(math.isfinite(x) and x>=0 for x in b)
            log=Path(str(f)+".log").read_text()
            raw=float(re.search(fr'positions {n} loss (\S+)',log)[1])
            scale,loss=map(float,re.search(r'best scale x([0-9.]+): loss (\S+)',log).groups())
            assert abs(sum(b)/n-loss)<0.00000051
            scores[a].append([sum(b[i:i+16]) for i in range(0,len(b),16)])
            print(f"{a:10} {seed} {raw:.6f} {scale:.4f} {sum(b)/n:.8f}")
    rng=random.Random(102)
    m=len(scores["base"][0])
    draws=[rng.choices(range(m),k=m) for _ in range(5000)]
    print("relative loss reduction %, seed 1, seed 2, mean [paired 95%]")
    for a,c in [("lanes","base"),("pm-add","base"),("pm-cross","base"),("pm-add","lanes"),("pm-cross","lanes"),("pm-cross","pm-add")]:
        def gain(i,j):
            return 100*(1-sum(i)/sum(j))
        pairs=list(zip(scores[a],scores[c]))
        v=[gain(i,j) for i,j in pairs]
        boot=sorted(sum(gain((i[k] for k in r),(j[k] for k in r)) for i,j in pairs)/2 for r in draws)
        print(f"{a} vs {c}: {v[0]:+.3f} {v[1]:+.3f} {sum(v)/2:+.3f} [{boot[125]:+.3f},{boot[4874]:+.3f}]")
        if a=="pm-cross" and c!="base": wins.extend(v)
print("Cross beats both controls in both seeds and pools:",min(wins)>0)
