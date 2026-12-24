"""rep.py BINARY NETBINARY OUT K: BINARY with the net embedded in NETBINARY, its weight set K copied into all 64 (K<0: as is)"""
import sys
L=76354088; n=768*1536
def at(d):
    j=d.find(b"RDN8"); c=[]
    while j>=0: c.append(j); j=d.find(b"RDN8",j+1)
    c=[j for j in c if len(d)-j>=L and d[j+4:j+8]==ref[4:8]] if ref else [j for j in c if len(d)-j>=L]
    return c[0]
ref=None
d=bytearray(open(sys.argv[1],"rb").read()); s=open(sys.argv[2],"rb").read(); k=int(sys.argv[4])
i=at(d); j=at(s); net=bytearray(s[j:j+L])
if k>=0: net[8:8+64*n]=bytes(net[8+k*n:8+(k+1)*n])*64
d[i:i+L]=net; open(sys.argv[3],"wb").write(d)
