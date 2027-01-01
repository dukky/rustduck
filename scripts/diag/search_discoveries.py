"""Offline diagnostics only. Pass the data directory containing both research archives."""
from pathlib import Path
from math import log
from statistics import mean
import sys
import tarfile

from quiet_survivors import records


def iterations(folder):
    import gzip
    import json
    from math import exp
    from random import Random
    from collections import defaultdict
    from quiet_survivors import quiet_moves

    with tarfile.open(folder/'bet-second-opinion-1231-data.tgz') as t:
        scales = json.load(t.extractfile('judge-scales.json'))
        div = [scales[k] for k in ('plentychess-8.0.0','obsidian-16.0')]
        values = {}
        for f in ('arch.txt','judged.txt'):
            for line in t.extractfile(f):
                k,a,b = line.decode().split()
                if 'None' not in (a,b):
                    values.setdefault(k,tuple(1/(1+exp(max(-40,min(40,int(x)/d))))
                                              for x,d in zip((a,b),div)))
        for k,v in json.load(t.extractfile('ends.json')).items():
            values[k] = (v,v)
        pos = {x['id']:x['at'] for x in map(json.loads,gzip.GzipFile(fileobj=t.extractfile('pick.jsonl.gz')))}
        excluded = {}
        for line in t.extractfile('out/gap.txt'):
            key,_,score,_ = line.decode().split()
            if score != 'None':
                excluded[key] = int(score)
        games = {}
        for line in t.extractfile('out/main.txt'):
            k,*_,trace = line.decode().strip().split('\t')
            games[k] = [(int(n),int(s),m) for d,n,s,m,*rest in
                        (a.split(':') for a in trace.split())]
    for start,end in [(25000,100000),(100000,500000),(5000,25000)]:
        groups = defaultdict(list)
        eligible = 0
        for k,its in games.items():
            early = [it for it in its if it[0]<=start]
            late = [it for it in its if it[0]<=end]
            if not early or not late or abs(late[-1][1])>450:
                continue
            eligible += 1
            _,a,m = early[-1]
            _,b,n = late[-1]
            if m == n:
                continue
            u,v = (values.get(k+'|'+move) for move in (m,n))
            delta = tuple(r-l for l,r in zip(u,v)) if u and v else None
            game = k.rsplit('|',1)[0]
            tags = ['switch', 'rise' if b-a>=50 else 'other']
            if end==100000 and k in excluded and b-excluded[k]>=50:
                tags.append('excluded gap')
                if b-a>=50:
                    tags.append('rise and gap')
            if b-a<=-50:
                tags.append('fall')
            if b-a>=50:
                tags.append(k[0])
                if end<500000 and n==its[-1][2]:
                    tags.append('retained')
                if len(quiet_moves('fen '+pos[k],[m,n]))==2:
                    tags.append('both quiet')
                if abs(a)<=450:
                    tags.append('early also bounded')
            for tag in tags:
                groups[tag].append((game,delta,n==its[-1][2]))
        print(start,end,'eligible',eligible)
        for tag,rows in groups.items():
            clusters = defaultdict(list)
            for game,d,_ in rows:
                if d:
                    clusters[game].append(mean(d))
            data = [mean(d) for _,d,_ in rows if d]
            if not data:
                continue
            pairs = [(sum(v),len(v)) for v in clusters.values()]
            rng = Random(47)
            def draw():
                x,y = zip(*rng.choices(pairs,k=len(pairs)))
                return sum(x)/sum(y)
            ci = sorted(draw() for _ in range(1000))
            print(tag,len(rows),len(data),sum(d>=.05 for d in data),sum(d<=-.05 for d in data),
                  *(round(100*x,2) for x in (mean(data),ci[25],ci[974])),
                  'both',sum(min(d)>=.05 for _,d,_ in rows if d),
                  sum(max(d)<=-.05 for _,d,_ in rows if d),'final',sum(r for _,_,r in rows))


def moves(folder):
    roots = list(records(folder/'pos.txt'))
    judge = {k:y for k,_,y in records(folder/'judge.txt')}
    with tarfile.open(folder/'net-values-and-census.tgz') as t:
        for net in ('EMBED','1223-kb64a-full'):
            raw = {k.decode():list(map(int, vals)) for tag,k,*vals in
                   (line.split() for line in t.extractfile(f'bout/{net}.txt')) if tag == b'Q'}
            stats = []
            for k,_,y in roots:
                q = dict(zip(y,raw[k],strict=True))
                ceiling = round(300*log(max(y.values())/(1-max(y.values()))))
                if abs(ceiling)>450 or max(q.values())>2000:
                    continue
                m = min(q, key=lambda m:(-q[m],m))
                z = judge.get(k)
                stats.append((q[m]-ceiling, max(y.values())-y[m],
                              max(z.values())-z[m] if z else None))
            print(net,len(stats),'overshoot, n, serious misses, outside n and serious misses')
            for lo,hi in ((-10000,0),(0,50),(50,100),(100,10000)):
                rows = [(y,z) for x,y,z in stats if lo<x<=hi]
                print(lo,hi,len(rows),sum(y>=.05-1e-9 for y,z in rows),
                      sum(z is not None for y,z in rows),
                      sum(z is not None and z>=.05-1e-9 for y,z in rows))


if __name__ == '__main__':
    data = Path(sys.argv[1])
    iterations(data)
    moves(data/'tactical-rank-1229')
