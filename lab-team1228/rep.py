import sys,math
D={}
for l in open(sys.argv[1]): i,c,r,_=l.split(); D.setdefault(i,[]).append(float(r))
v=[sum(x)/2 for x in D.values() if len(x)==2]; n=len(v); m=sum(v)/n; s=(sum((x-m)**2 for x in v)/(n-1)/n)**.5; E=lambda p:-400*math.log10(1/p-1)
print('games',2*n,'score %.3f Elo %+.1f [%+.1f, %+.1f]'%(m,E(m),E(m-1.96*s),E(m+1.96*s)))
