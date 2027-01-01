"""Audit archived evaluation mixtures with fixed equal weights. No engine runs."""
from math import exp, sqrt
from pathlib import Path
from random import Random
from statistics import mean, stdev
import sys
import tarfile

from quiet_survivors import records


def validation(path):
    # Reproduce tactical-rank-1229:tools/rank/valfen.py's selection and POV.
    data = path.read_bytes()
    candidates = list(range(0, len(data)//32 - 200, 200))
    Random(7).shuffle(candidates)
    starts = sorted(candidates[:1000])
    for start in starts:
        for i in range(start, start+200):
            offset = i*32+24
            score = int.from_bytes(data[offset:offset+2], 'little', signed=True)
            result, side = data[offset+2:offset+4]
            sign = 1-2*side
            yield .5*(.5+(result/2-.5)*sign) + .5/(1+exp(-score*sign/400))


def measure(folder):
    targets = list(validation(folder/'val-g19.bin'))
    archive = folder/'tactical-rank-1229'
    judges = [list(records(archive/name)) for name in ('pos.txt','judge.txt')]
    members = ['EMBED','1223-kb64a-full','1228-inputs-h1024-rel512c',
               '1226-inputs-rel512c','1226-inputs-rel256','1226-data-own-60']
    static, moves = [], []
    with tarfile.open(archive/'net-values-and-census.tgz') as t:
        for name in members:
            values, scores = [], {}
            for line in t.extractfile(f'bout/{name}.txt'):
                if line.startswith(b'V '):
                    values.append(int(line[2:]))
                elif line.startswith(b'Q '):
                    _,key,*row = line.split()
                    scores[key.decode()] = list(map(int,row))
            assert len(values)==len(targets)
            static.append(values)
            moves.append(scores)
    for partner in (1,3):
        for roots in judges:
            cases = []
            strata = {}
            for key,_,labels in roots:
                scores = list(zip(moves[0][key],moves[partner][key],strict=True))
                top = max(range(len(scores)),key=lambda i:sum(scores[i]))
                a,b = scores[top]
                value = list(labels.values())[top]
                if a+b:
                    wrong = (value <= .45 if a+b>0 else value >= .55)
                    if abs(a+b)<300:
                        key_bin = (a+b>0,abs(a+b)//50)
                        arms = strata.setdefault(key_bin, [[],[]])
                        arms[abs(a-b)>=75].append(wrong)
                    cases.append((abs(a+b)//2,abs(a-b),wrong))
            matched = [(len(high),sum(high),mean(low)*len(high))
                       for low,high in strata.values() if low and high]
            print('matched',partner,len(roots),[round(sum(v),2) for v in zip(*matched)])
            # Absolute distance from the draw threshold, fixed bins.
            for low,high in ((0,75),(75,150),(150,300)):
                for disagreement in (False,True):
                    selected = [value for margin,d,value in cases
                                if low<=margin<high and (d>=75)==disagreement]
                    if selected:
                        print(partner,len(roots),low,disagreement,len(selected),sum(selected),round(mean(selected),3))
    # Fit a scalar on every tenth position of the first 100k, evaluate on the remaining 100k.
    first = None
    for group in ('0','1','2','3','01','02','03','0234','012345','12345'):
        idx = list(map(int,group))
        predictions = [sum(row)/(200*len(idx)) for row in zip(*(static[i] for i in idx))]
        loss = [(1/(1+exp(-s))-y)**2 for s,y in zip(predictions,targets)]
        blocks = [sum(loss[j:j+200])/200 for j in range(0,len(loss),200)]
        def scale_loss(factor):
            return sum((1/(1+exp(-s*factor))-t)**2
                       for s,t in zip(predictions[:100000:10],targets[:100000:10]))
        scale = min((x/100 for x in range(80,121)),key=scale_loss)
        scaled = [(1/(1+exp(-s*scale))-t)**2
                  for s,t in zip(predictions[100000:],targets[100000:])]
        samples = [blocks,[sum(scaled[j:j+200])/200 for j in range(0,len(scaled),200)]]
        for roots in judges:
            regrets = []
            for key,_,labels in roots:
                scores = [sum(row) for row in zip(*(moves[i][key] for i in idx),strict=True)]
                assert len(scores)==len(labels)
                top = max(scores)
                selected = [y for s,y in zip(scores,labels.values()) if s==top]
                regrets.append(max(labels.values())-sum(selected)/len(selected))
            samples.append(regrets)
        if first is None:
            first = samples
        print(group,scale,end=' ')
        for sample,baseline in zip(samples,first):
            delta = [a-b for a,b in zip(sample,baseline)]
            print(f'{mean(sample):.6f} ({mean(delta):+.6f} +/- {1.96*stdev(delta)/sqrt(len(delta)):.6f})',end=' ')
        print()


if __name__=='__main__':
    measure(Path(sys.argv[1]))
