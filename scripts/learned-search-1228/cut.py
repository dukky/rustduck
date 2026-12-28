# only the node samples of step 1b, evened out over depth
import random; random.seed(4)
for k in range(6):
    by={}
    for l in open(f's{k}.txt'):
        if l[0]=='N': by.setdefault(min(int(l.split(' ',3)[2]),9),[]).append(l)
    o=[]
    for d,v in by.items(): random.shuffle(v); o+=v[:1700]
    random.shuffle(o); open(f's{k}.txt.n','w').writelines(o); print({d:len(v) for d,v in sorted(by.items())},len(o))
