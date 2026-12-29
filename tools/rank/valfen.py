import random,sys,math
f=open('/Users/andreasholley/rustduck-data/val-g19.bin','rb').read(); n=len(f)//32; print(n)
random.seed(7); P='PNBRQK'
o=open('val.fen','w'); q=open('val.lab','w')
st=[b for b in range(0,n-200,200)]; random.shuffle(st)
for b in sorted(st[:1000]):          # 1000 blocks of 200 consecutive records
  for i in range(b,b+200):
    r=f[i*32:i*32+32]; occ=int.from_bytes(r[:8],'little'); sc=int.from_bytes(r[24:26],'little',signed=True); res=r[26]; stm=r[27]
    bd={}; k=0
    for s in range(64):
        if occ>>s&1:
            c=(r[8+k//2]>>(4*(k&1)))&15; k+=1; bd[s]=P[c] if c<6 else P[c-8].lower()
    rows=[]
    for y in range(7,-1,-1):
        s='';e=0
        for x in range(8):
            c=bd.get(y*8+x)
            if c: s+=(str(e) if e else '')+c; e=0
            else: e+=1
        rows.append(s+(str(e) if e else ''))
    o.write('/'.join(rows)+(' b' if stm else ' w')+' - - 0 1\n'); q.write(f'{sc} {res} {stm}\n')
