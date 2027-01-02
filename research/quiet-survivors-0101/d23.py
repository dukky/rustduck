# d23.py : gate for depth 2-3 with the child's hash entry, probed only for moves near the gate. stdlib
import glob
S=[]
for f in glob.glob('b.*'):
    for l in open(f):
        t=l.split(); d=int(t[2])
        if d not in(2,3): continue
        sem,g,esc,att,see=int(t[6]),int(t[7]),int(t[11]),int(t[13]),int(t[14]); cb,cs=int(t[28]),int(t[30])
        S.append((sem+min(300,max(-150,g))/2+72*esc+56*(att>0),see,1 if cb==2 and cs>0 else -1 if cb==1 and cs<=0 else 0,t[32]=='1' and int(t[33])%2,t[32]=='1',int(t[27])))
n=len(S); R=sum(s[3] for s in S); print(n,'moves',R,'right')
print('ask over / look over: asked(net) %  looked up %  right found %')
for T in (40,30,20,10,0,-10,-20):
    for L in (T,T-20,T-40,T-80,-10**6):
        a=[s for s in S if (s[1] and s[0]>T and s[2]>=0) or (s[0]>L and s[2]>0)]; look=sum(1 for s in S if s[0]>L or (s[1] and s[0]>T))
        print(f'{T:4d} {L:8d}: {100*sum(1 for s in a if not s[5])/n:5.2f} {100*look/n:6.1f} {100*sum(s[3] for s in a)/R:6.1f}   asked {100*len(a)/n:.2f} survive {100*sum(s[4] for s in a)/len(a):.0f}%')
