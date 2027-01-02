# pick.py: copies randomly chosen whole chunks of packed files into small packed files; sources are opened for reading only
import os,struct,random,sys,hashlib
H=os.path.expanduser('~'); D=H+'/rustduck-data/'; O=H+'/agent-runs/full-net-0102/'; os.makedirs(O,exist_ok=True)
E='/mnt/e/rustfish-t80/'
plan=[(D+'local/D2021.train.rfp',16),(D+'local/D2022.train.rfp',16),(D+'local/D2027.train.rfp',16),
 (D+'local/D2058.rfp',8),(D+'local/D2071.rfp',8),(D+'local/D2072.rfp',8),
 (D+'local/D2080.rfp',6),(D+'local/D2081.rfp',6),(D+'local/D2082.rfp',6),(D+'local/D2100.rfp',6),
 (D+'t80/t80-2024-01-jan.rfp',16),(D+'t80/t80-2024-02-feb.rfp',24),(D+'t80/t80-2024-04-apr.rfp',24),
 (E+'t80-2023-11-nov.rfp',16),(E+'t80-2023-12-dec.rfp',16)]
for p,k in plan:
    f=os.open(p,os.O_RDONLY); n=os.fstat(f).st_size; at=8; ch=[]
    assert os.pread(f,8,0)==b'RFPACK1\0'
    # all headers: one 20-byte read a chunk
    while at<n:
        h=os.pread(f,20,at); assert h[:4]==b'RFCK'; c,l=struct.unpack('<II',h[4:12]); ch.append((at,20+l,c)); at+=20+l
        if p.startswith(E) and len(ch)>=6000: break   # slow drive: the first 6000 chunks only
    r=random.Random('full-net-0102 '+os.path.basename(p)); pick=sorted(r.sample(range(len(ch)),k))
    b=os.path.basename(p)
    with open(O+b,'wb') as o, open(O+b+'.idx','w') as x:
        o.write(b'RFPACK1\0')
        for i in pick: o.write(os.pread(f,ch[i][1],ch[i][0])); print(i,ch[i][2],file=x)
    print(b,len(ch),sum(c[2] for c in ch),'picked',pick[0],pick[-1],sum(ch[i][2] for i in pick),flush=True)
