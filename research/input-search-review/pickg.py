import groups as g,random
def code(k):
    (ca,ka),(cb,kb),df,dr,cl=k
    return (((((ca*6+ka)*12+cb*6+kb)*8+df)*15+dr+7)*3+cl)
if __name__=='__main__':
    G,t=g.groups('s-pst.bin'); b={k:v for k,v in G.items() if v[1]>=5000}
    o=sorted(b,key=lambda k:-b[k][0]); random.seed(4)
    sel=o[:60]+random.sample(o[60:1000],40)+random.sample([k for k in o[1000:] if b[k][1]>100000],40)
    open('gl.txt','w').write(' '.join(str(code(k)) for k in sel))
