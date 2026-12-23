import glob,random
random.seed(1223); games=[];cur=[];last=0
for f in sorted(glob.glob('/home/USER/dgtest/raw-t*.txt')):
    for l in open(f):
        p=l.split(' | ')
        if len(p)<3: continue
        n=int(p[0].split()[5])
        if n<last: games.append(cur);cur=[]
        last=n
        if abs(int(p[1]))<=300: cur.append(p[0])
    games.append(cur);cur=[]
games=[g for g in games if g]
out=[];used=set()
for r in range(20):
    for i,g in enumerate(games):
        x=random.choice(g)
        if x not in used: used.add(x);out.append(x)
out=out[:2400]; random.shuffle(out)
open('/home/USER/agents/policy-prior/pos.txt','w').write('\n'.join(out)+'\n')
print(len(games),len(out),sum(sum(c.isalpha() for c in x.split()[0]) for x in out)/len(out))
