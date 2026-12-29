# treestat.py POS COUNT NODES "Opt=v,..;Opt=v,.." : 1 thread, then 8 threads for each setting, in one process (tree of each compared with the one-thread tree)
import sys,collections
from eng import *
pos,cnt,n,arms=sys.argv[1:]; P=[l.rstrip().split(';')[1] for l in open(pos)][::max(1,2349//int(cnt))]; arms=arms.split(';')
e=Eng('./log-bin',[('Hash',64)]); A=collections.defaultdict(lambda:collections.Counter()); R=collections.defaultdict(lambda:collections.defaultdict(lambda:[0]*6))
def run(a,p):
    e.new(); e.w('position '+p); e.w(f'go nodes {n}')
    while not (l:=e.p.stdout.readline()).startswith('bestmove'):
        x=l.split()
        if 'teamrow' in x:
            for i,v in enumerate(x[4:]): R[a][int(x[3])][i]+=int(v)
        if 'teamsum' in x:
            k=None
            for w in x[3:]:
                if w.isdigit(): c+=1; A[a][f'{k}{c}']+=int(w)
                else: k=w; c=0
def opts(o):
    for x in o.split(','):
        if x: e.w('setoption name %s value %s'%tuple(x.split('=')))
Z='TeamDefer=0,TeamMode=1,TeamRand=0,TeamSkip=0,TeamRoot=0,TeamStop=0'
for p in P:
    for a in ['1T']+arms:
        # the one-thread tree is made again before each arm, so 'last' is always the one-thread tree
        if a!='1T': opts(Z+',Threads=1'); run('ref',p); opts('Threads=8,'+a); run(a,p)
        else: opts(Z+',Threads=1'); run('x',p); run('1T',p)
e.quit()
for a in ['1T']+arms:
    t=A[a]; tot=t['total1']; print(f'\n[{a}] nodes {tot//len(P)} visits {t["visits1"]//len(P)} distinct positions {t["positions1"]/t["visits1"]:.3f} of visits, distinct (position, depth) {t["pairs1"]/t["visits1"]:.3f}, threads per position {t["threadpositions1"]/t["positions1"]:.3f}; nodes under a search running elsewhere now {t["now1"]/tot:.3f}, finished elsewhere before {t["before1"]/tot:.3f}; spent after another thread had the ending bound {t["stale1"]/tot:.3f} (depth 1-3 {t["stale2"]/tot:.3f}, 4-7 {t["stale3"]/tot:.3f}, 8+ {t["stale4"]/tot:.3f})')
    for k in('low','mid','high'): print(f'   {k}: positions {t[k+"1"]//len(P)}, of them in the one-thread tree at that depth or more {t[k+"2"]/max(1,t[k+"1"]):.3f}; one-thread tree has {t[k+"3"]//len(P)}')
    print('   depth: visits, share of visits and of nodes repeated now, nodes finished before, nodes other window now')
    for d,r in sorted(R[a].items()): print(f'   {d:2d} {r[0]//len(P):7d} {r[5]/max(1,r[0]):.4f} {r[2]/max(1,r[1]):.3f} {r[3]/max(1,r[1]):.3f} {r[4]/max(1,r[1]):.3f}')
