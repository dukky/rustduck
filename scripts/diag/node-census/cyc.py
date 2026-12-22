#!/usr/bin/env python3
"""cyc.py ROUNDS NAME=opts;opts ... : interleaved user cycles and instructions per searched node, 20 positions x 500k nodes.
First config is the baseline; it also runs as 'dup'. Prints log-ratio of the faster half and all rounds."""
import subprocess,sys,random,math,os,re,statistics as st
rounds=int(sys.argv[1]); cfg=[a.split('=',1) for a in sys.argv[2:]]; cfg=[(n,[o for o in v.split(';') if o]) for n,v in cfg]
cfg.append(('dup',cfg[0][1]))
pos=open('c60.in').read().split('\n')[:60]
perf=os.path.expanduser('~/agent-runs/speed/perf')
env=dict(os.environ)
if env.get('AVX2'): env.update(RUSTDUCK_NO_AVX512='1',RUSTDUCK_NO_VNNI='1')
B=os.environ.get('BIN','./proto')
def run(opts):
    inp='\n'.join([f"setoption name {o.split(':')[0]} value {o.split(':')[1]}" for o in opts]+pos+['quit',''])
    p=subprocess.run([perf,'stat','-x,','-e','cycles:u,instructions:u',B],input=inp,capture_output=True,text=True,env=env)
    c,i=[int(l.split(',')[0]) for l in p.stderr.strip().split('\n')[-2:]]
    n=0;last=0
    for l in p.stdout.split('\n'):
        m=re.search(r'nodes (\d+)',l)
        if m: last=int(m[1])
        if l.startswith('bestmove'): n+=last
    return c/n,i/n
res={n:[] for n,_ in cfg}
for r in range(rounds):
    order=cfg[:]; random.shuffle(order)
    for n,o in order: res[n].append(run(o))
b=cfg[0][0]
for n in res:
    d=[100*math.log(x[0]/y[0]) for x,y in zip(res[n],res[b])]
    q=lambda k:st.mean(sorted(x[0] for x in res[k])[:max(1,rounds//2)])
    se=(st.stdev(d)/rounds**.5 if rounds>1 else 0)
    print(f"{n:10} cyc/node {q(n):.0f} paired {st.mean(d):+.1f}% +-{2.2*se:.1f} fasthalf {100*math.log(q(n)/q(b)):+.1f}% instr {100*math.log(res[n][0][1]/res[b][0][1]):+.1f}%")
