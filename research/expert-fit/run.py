"""Run at most one two-thread job, then reload each export separately."""
from pathlib import Path
import os, sys, subprocess, time, hashlib, json
root=Path(os.environ.get("RUSTDUCK_DATA",Path.home()/"rustduck-data"))
exe=Path("tools/nnue-trainer/target/release/nnue-trainer")
n=int(sys.argv[1]) if __name__=="__main__" else 0
out=Path("tmp/fit")/str(n)
out.mkdir(parents=True,exist_ok=True)
sources=[root/"local"/(name+".rfp") for name in ("R3001","R3002","L1013","L1014","L1015","L1016")]
common="--buckets 8 --king-buckets kb8m --head pairwise-skip --lambda 0.5 --threads 2 --rel full --rel-width 128 --rel-clip 127 --pawn-pairs near".split()
def run(cmd,log):
    with log.open("w") as f:
        subprocess.run([exe,*cmd],stdout=f,stderr=subprocess.STDOUT,check=True,env={**os.environ,"NNUE_PROGRESS_SECS":"20"})
    return log.read_text()
def train(seed,arm):
    tag=f"{seed}-{arm}"
    more=[] if arm=="base" else ["--tree",arm,"--tree-width","16","--tree-into","head","--tree-rate","1"]
    net=out/(tag+".bin")
    last=out/(tag+".e1.bin")
    t=time.monotonic()
    print("start",tag,flush=True)
    trainlog=run(["train",*[s for p in sources for s in ("--data",p)],"--out",net,"--hidden","256","--factorise","--mirror","--epochs","1","--epoch-size",str(n),"--lr","0.001","--lr-end","0.00001","--wdl-skip","4","--seed",str(seed),"--shuffle-buffer","1048576","--loader-threads","0","--ft-clip","0.498039","--checkpoint","/dev/null",*common,*more],out/(tag+".log"))
    assert "epoch 1 " in trainlog and last.exists()
    if more: assert "training and in validation" in trainlog
    for v,p in [("V",root/"val-current.bin"),("H",Path("tmp/fit/hold.bin"))]:
        if v=="H" and n<500000: continue
        blocks=out/(tag+"."+v)
        result=run(["eval","--net",last,"--val",p,"--best-scale","--blocks",blocks,*common,*more],out/(tag+"."+v+".log"))
        assert blocks.stat().st_size==8*((p.stat().st_size//32+511)//512)
        print(tag,v,next(l for l in result.splitlines() if "best scale x" in l),round(time.monotonic()-t,1),flush=True)
if __name__=="__main__":
    for item in sys.argv[2:]:
        seed,arm=item.split(":",1)
        train(int(seed),arm)
