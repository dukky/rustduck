import json,collections
from first import longest
c=collections.defaultdict(lambda:[0,0,0])
for l in open("games.jsonl"):
    g=json.loads(l);v=c[g["opp"]];v[0]+=1;v[1]+=g["r"]<1 and longest(g,1,1.0)[0]>=20;v[2]+=g["r"]==0
json.dump(c,open("counts.json","w"));print(dict(c))
