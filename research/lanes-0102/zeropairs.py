"""zeropairs.py NET REL OUT: the net and its relation rows as one file, with pawn-pair rows of zeros behind them (the next net's
inputs; zeros, so the search tree stays)."""
import sys,struct,zlib
net=open(sys.argv[1],'rb').read(); rel=open(sys.argv[2],'rb').read()
m,v,z,cols,rows,chk=struct.unpack('<4sBBHII',rel[:16]); body=rel[16:]
assert zlib.adler32(body,zlib.adler32(net))==chk and rows==75040
body+=bytes(906*cols)
open(sys.argv[3],'wb').write(net+struct.pack('<4sBBHII',m,v,z,cols,rows+906,zlib.adler32(body,zlib.adler32(net)))+body)
