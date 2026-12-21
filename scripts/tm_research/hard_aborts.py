import re, sys, statistics
from datetime import datetime
pat = re.compile(r'^\[(\w+)\s*\] \[(\d+):(\d+):([\d.]+)\] <\s*(\S+)>\s+(\S+) (<---|--->) (.*)$')
def ts(h,m,s): return int(h)*3600+int(m)*60+float(s)
def limits(t, opp, base=107, pct=0, mtg=20, ov=10):
    usable=max(1,t-ov); cap=usable//2
    soft=max(1,min((usable//mtg)*base//100,cap)); hard=max(soft,min(soft*3,usable*4//5))
    if pct:
        adj=soft*pct*(t-opp)//(100*max(1,t+opp)); soft=max(1,min(soft+adj,min(cap,hard)))
    return soft,hard
turns=[]
for path in sys.argv[1:]:
    cur={}; pos={}
    for line in open(path, errors='replace'):
        m=pat.match(line.rstrip('\n'))
        if not m: continue
        kind,h,mi,s,thr,eng,d,msg=m.groups()
        if not eng.startswith('rustduck'): continue
        key=(thr,eng); t=ts(h,mi,s)
        if d=='<---' and msg.startswith('position '):
            f=msg.split(); stm=f[3] if f[1]=='fen' else 'w'
            nm=len(f)-f.index('moves')-1 if 'moves' in f else 0
            if nm%2: stm='b' if stm=='w' else 'w'
            pos[key]=stm
        if d=='<---' and msg.startswith('go '):
            f=msg.split(); kv={f[i]:int(f[i+1]) for i in range(1,len(f)-1,2) if f[i+1].lstrip('-').isdigit()}
            cur[key]={'go':t,'kv':kv,'iters':[],'stm':pos.get(key,'w')}
        elif d=='--->' and key in cur:
            if msg.startswith('info depth'):
                f=msg.split(); dd=int(f[2]); tm=int(f[f.index('time')+1]); nd=int(f[f.index('nodes')+1])
                cur[key]['iters'].append((dd,nd,tm))
            elif msg.startswith('bestmove'):
                c=cur.pop(key); c['end']=t; c['arm']=path; turns.append(c)
print('turns',len(turns))
waste=[];el=[];ab=0;n=0;ratio=[];nextratio=[]
for c in turns:
    if not c['iters']: continue
    kv=c['kv']; side='w'  # determine own clock: unknown side; use position? use both
    e=(c['end']-c['go'])*1000
    last=c['iters'][-1][2]
    n+=1; el.append(e); waste.append(max(0,e-last))
    if e-last> max(20,0.3*e): ab+=1
    its=[x for x in c['iters'] if x[2]>=5]
    for a,b in zip(its,its[1:]):
        if a[2]>0: ratio.append(b[2]/a[2])
print('turns with iters',n,'total time s',sum(el)/1000,'time after last completed iter s',sum(waste)/1000, 'share %.1f%%'%(100*sum(waste)/sum(el)))
print('turns where >30%% of time was after last completed iteration: %d (%.1f%%)'%(ab,100*ab/n))
ratio.sort(); print('iteration time growth ratio median %.2f p25 %.2f p75 %.2f'%(ratio[len(ratio)//2],ratio[len(ratio)//4],ratio[3*len(ratio)//4]))

import collections
rows=[]
for c in turns:
    if not c['iters']: continue
    kv=c['kv']; own=kv['wtime' if c['stm']=='w' else 'btime']; opp=kv['btime' if c['stm']=='w' else 'wtime']
    soft,hard=limits(own,opp)
    e=(c['end']-c['go'])*1000; last=c['iters'][-1][2]
    rows.append((soft,hard,e,last,len(c['iters'])))
ab=[r for r in rows if r[2]-r[3]>max(20,0.3*r[2])]
print('abort turns',len(ab),'of',len(rows))
print('elapsed/hard at end for aborts: median %.2f'%statistics.median(r[2]/r[1] for r in ab))
print('last completed iter time/soft for aborts: median %.2f p25 %.2f p75 %.2f'%tuple(statistics.quantiles([r[3]/r[0] for r in ab],n=4)[i] for i in (1,0,2)))
print('all turns: spend/soft median %.2f mean %.2f'%(statistics.median(r[2]/r[0] for r in rows),statistics.mean(r[2]/r[0] for r in rows)))
print('wasted ms in aborts / total ms: %.1f%%'%(100*sum(r[2]-r[3] for r in ab)/sum(r[2] for r in rows)))
print('wasted small (non-abort) share: %.1f%%'%(100*sum(r[2]-r[3] for r in rows if r not in ab)/sum(r[2] for r in rows)))
