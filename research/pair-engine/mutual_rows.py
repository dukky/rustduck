from array import array
W=array('b',open('net/rel.bin','rb').read()[16:])
def reach(k,s):
    f,r=s%8,s//8; o=[]
    for t in range(64):
        df,dr=t%8-f,t//8-r; af,ar=abs(df),abs(dr); d=af==ar and af>0; l=(af==0)!=(ar==0)
        on=[af==1 and dr==1 and 0<r<7, af*ar==2, d, l, d or l, (d or l) and af<=1 and ar<=1, af==1 and dr==-1 and 0<r<7][k]
        if on:o.append(t)
    return o
pairs={};row=0
for c in range(2):
    for k in range(6):
        for s in range(64):
            for t in reach(6 if c and k==0 else k,s):
                for v in range(10):
                    vc,vk=v//5,v%5
                    if not(vk==0 and t//8 in(0,7)):
                        a=c*384+k*64+s; b=vc*384+vk*64+t
                        pairs.setdefault((min(a,b),max(a,b)),[]).append(row)
                    row+=1
print(row,len(pairs),sum(len(x)==2 for x in pairs.values()))

n=v=0;top=0
for x in pairs.values():
    if len(x)==2:
        a,b=(W[512*i:512*i+512] for i in x)
        t=[abs(p+q) for p,q in zip(a,b)]; m=max(t); top=max(top,m)
        if m>127: n+=1; v+=sum(q>127 for q in t)
print('over 127: pairs',n,'values',v,'max',top)
