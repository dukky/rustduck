import sys, struct
inp, outp, stride = sys.argv[1], sys.argv[2], int(sys.argv[3])
P = "pnbrqk"
with open(inp,'rb') as f, open(outp,'w') as o:
    i = 0
    while True:
        r = f.read(32)
        if len(r) < 32: break
        if i % stride == 0:
            occ = struct.unpack('<Q', r[:8])[0]
            sq = [None]*64; n = 0
            for s in range(64):
                if occ >> s & 1:
                    nib = (r[8 + n//2] >> (4*(n&1))) & 15
                    c = P[nib & 7]
                    sq[s] = c if nib & 8 else c.upper()
                    n += 1
            rows = []
            for rank in range(7,-1,-1):
                row=''; e=0
                for file in range(8):
                    p = sq[rank*8+file]
                    if p is None: e+=1
                    else:
                        if e: row+=str(e); e=0
                        row+=p
                if e: row+=str(e)
                rows.append(row)
            score = struct.unpack('<h', r[24:26])[0]
            res = ['0.0','0.5','1.0'][r[26]]
            stm = 'w' if r[27]==0 else 'b'
            o.write(f"{'/'.join(rows)} {stm} - - 0 1 | {score} | {res}\n")
        i += 1
