import sys,collections
c=collections.Counter()
for f in sys.argv[1:]:
    for l in open(f):
        if l.startswith('CNT'): _,k,v=l.split(); c[k]+=int(v)
N=c['nm.calls']+c['qs.calls']-c['nm.to_qs']-c['nm.razor']
print('nodes',N)
for k in sorted(c): print(f'{k:45s} {c[k]:12d} {100*c[k]/N:8.2f} per 100 nodes')
