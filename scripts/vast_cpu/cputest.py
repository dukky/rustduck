#!/usr/bin/env python3
# commit-check: owner's yes 29 Dec, all rental tests together at most $1.00: 12 minutes on each of a few many-core machines, speed only
import queue, concurrent.futures.thread, sys, os, time, signal, subprocess
from pathlib import Path
sys.path.insert(0,os.path.expanduser("~/agent-runs/trial5080/code")); import trial as T
D=Path("~/agent-runs/cpurent").expanduser(); api=T.Api(T.KEY.read_text().strip()); say=T.say; T.set_signals(); spent=0.0; CAP=float(sys.argv[1]); MIN=15
SETUP="""export DEBIAN_FRONTEND=noninteractive; T0=$(date +%s); apt-get update -qq; apt-get install -y -qq --no-install-recommends git build-essential curl ca-certificates dmidecode numactl > /dev/null 2>&1
curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal > /dev/null 2>&1; . ~/.cargo/env; git clone -q --depth 1 https://github.com/dukky/rustduck.git rd; cd rd; RUSTFLAGS="-C target-cpu=native" cargo build --release -q 2>&1 | grep ^error
echo "ready after $(($(date +%s)-T0)) s"; lscpu | grep -E "Model name|^CPU\\(s\\)|Socket|L3|NUMA node\\(s\\)"; free -g | sed -n 2p; dmidecode -t memory 2>/dev/null | grep -E "^\\s+(Size: [0-9]|Speed: [0-9])" | sort | uniq -c | head -4; echo "load $(cut -d' ' -f1-3 /proc/loadavg)"; C=$(nproc)
one() { (printf 'setoption name Hash value 64\\nposition fen r2q1rk1/pp2bppp/2n1bn2/3p4/3N4/2N1B3/PP2BPPP/R2Q1RK1 w - - 0 11\\ngo movetime 9000\\n'; sleep 10.5; echo quit) | ./target/release/rustduck | grep -oE "nps [0-9]+" | tail -1; }
for n in 1 $((C/8)) $((C/4)) $((C/2)) $((C*3/4)) $C; do for i in $(seq $n); do one & done > /tmp/n; wait; awk -v n=$n '{s+=$2} END {printf "games %d: total %.1fM nps, each %.0fk\\n", n, s/1e6, s/NR/1e3}' /tmp/n; done
"""
def test(mid,typ):
    global spent
    o=[x for x in api.call("POST","/v0/bundles/",{"limit":50,"allocated_storage":20,"rentable":{"eq":True},"machine_id":{"eq":mid},"type":typ}).get("offers") or []]
    if not o: say(f"{mid}: no offer now"); return
    o=max(o,key=lambda x:x["cpu_cores_effective"]); bid=typ=="bid"; price=round(float(o["min_bid"])*1.25,3) if bid else float(o["dph_total"]); o["bid"]=price
    worst=price*MIN/60+1.5*float(o.get("inet_down_cost") or 0)+.1*float(o.get("inet_up_cost") or 0); say(f"## {mid} {o['cpu_name']} {o['cpu_cores_effective']:.0f} threads {o['cpu_ram']} MB {typ} ${price:.2f}/h at worst ${worst:.2f}, so far ${spent:.2f}")
    if spent+worst>CAP: say("does not fit"); return
    f=D/f"{mid}-{int(time.time())}"; f.mkdir(); sh=T.Ssh(f); label=f"cpu-test-{int(time.time())}"; t0=time.time(); end=t0+60*MIN; dog=T.start_watchdog(label,end+60,T.KEY); i=None
    try:
        i=T.rent(api,o,label,sh.pubkey,end,T.Limits(label="cpu-test-",disk=20,bid=bid)); T.Machine(api,sh,i,end,f,{}).wait_up(300)
        subprocess.run(sh.cmd(sh.at,"cat > /root/s.sh; cd /root; (nohup setsid sh -c 'bash s.sh > s.log 2>&1; echo END >> s.log' > /dev/null 2>&1 < /dev/null &)"),input=SETUP.encode(),timeout=40)
        x=""; lost=0
        while time.time()<end-45:
            time.sleep(10); rc,y=sh.run("cat /root/s.log",20)
            if rc==0: x=y; lost=0
            else: lost+=1
            if x.rstrip().endswith("END"): break
            if lost>3: say("LOST: "+str((api.instance(i) or {}).get("actual_status"))); break
        (f/"s.log").write_text(x); print(x,flush=True)
    except (Exception,T.Stop) as e: say(f"PROBLEM {type(e).__name__} {str(e)[:200]}")
    finally:
        ids={i} if i else set(); ids|={int(k["id"]) for k in api.labelled(label)}
        ok=all([api.destroy(k) for k in ids]); 
        if ok: dog.terminate()
        c=price*(time.time()-t0)/3600+1.5*float(o.get("inet_down_cost") or 0); spent+=c; say(f"destroyed {ok}, {(time.time()-t0)/60:.0f} min, about ${c:.2f}, credit {api.credit():.2f}")
for a in sys.argv[2:]:
    m,t=a.split(":"); test(int(m),t)
say("CPUTEST END")
