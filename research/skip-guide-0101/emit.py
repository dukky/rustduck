# emit.py TABLES.txt OUT.rs : the fitted tables as Rust: one array, and a sum with its places worked out
import sys; sys.argv,a=sys.argv[:1]+['','','',''],sys.argv[1:]
S=dict(d=9,p=12,c=5,s=13,E=4,e=11,h=14,q=14,k=6,K=2,f=4,t=4,v=6,z=6,a=7,x=3,l=3,o=4,w=16,i=2,y=2,g=2,T=4,S=8,D=8,B=8,m=2,to=64,fr=64,u=9,n=3)
NODE=set('d s E K i y T S m n'.split()); nm=lambda c:({'E':'margin4','K':'cut','T':'tt_depth','S':'tt_score','D':'dist','B':'best'}.get(c) or {'d':'depth','p':'pos','c':'class','s':'margin','e':'see','h':'hist','q':'cont','k':'kind','f':'from_state','t':'to_state','v':'victim','z':'zone','a':'answers','x':'reply','l':'left','o':'others','w':'pawn','i':'improving','y':'tt_pv','g':'check','m':'few','u':'cap','n':'hanging'}.get(c) or c)
L=[l.split() for l in open(a[0])]; cells=[]; node=[]; move=[]; 
for l in L[1:-1]:
    ix=l[0].split(',')[:-1]; off=len(cells); cells+=map(int,l[1:]); st=1; N_=[]; M_=[]
    for c in reversed(ix): (N_ if c in NODE else M_).append(f'{("n" if c in NODE else "m")}.{nm(c)} as usize'+(f' * {st}' if st>1 else '')); st*=S[c]
    j=len(node); node.append(' + '.join([str(off)]+N_)); move.append(f'at(n.base[{j}] as usize + '+' + '.join(M_)+')' if M_ else None)
worth=list(map(int,L[-1][1:]))
with open(a[1],'w') as f:
    w=f.write; w('// Written by research/skip-guide-0101/emit.py from the fitted tables; do not edit.\nuse super::{MoveBins, NodeBins};\n\n')
    w(f'pub(super) const TERMS: usize = {len(node)};\nconst BIAS: i32 = {L[0][0]};\n\npub(super) fn prepare(n: &mut NodeBins) {{\n    let b: [usize; TERMS] = [\n'+''.join(f'        {x},\n' for x in node)+'    ];\n    for (o, b) in n.base.iter_mut().zip(b) {\n        *o = b as u16;\n    }\n    n.fixed = BIAS'+''.join(f' + CELLS[n.base[{j}] as usize] as i32' for j,x in enumerate(move) if not x)+';\n}\n\n')
    DEAR=set('e t v z l'.split()); ch=lambda ix: any(c in DEAR for c in ix); ids=[l[0].split(',')[:-1] for l in L[1:-1]]
    for name,sel,doc in(('cheap',lambda x:not ch(x),'The terms that need neither the exchange nor attack sets, and the node\'s own.'),('dear',ch,'The others.')):
        w(f'/// {doc}\n#[inline(always)]\npub(super) fn {name}(n: &NodeBins, m: &MoveBins) -> i32 {{\n    let at = |i: usize| CELLS[i] as i32;\n    '+('n.fixed\n' if name=='cheap' else '0\n')+''.join(f'        + {x}\n' for x,ix in zip(move,ids) if x and sel(ix))+'}\n\n')
    # the most that victim, zone and left can add, by kind (and check, others)
    off={}; o=0
    for l,ix in zip(L[1:-1],ids): off[''.join(ix)]=o; o+=len(l)-1
    vz=[max(cells[off['kvg']+(k*6+v)*2+g] for v in range(6))+max(cells[off['kz']+k*6+z] for z in range(6)) for k in range(6) for g in range(2)] if 'kvg' in off else [0]*12
    lo=[max(cells[off['lo']+l*4+o_] for l in range(3)) for o_ in range(4)] if 'lo' in off else [0]*4
    w(f'/// The most that new victims and the king\'s squares can add, by kind and check; that unguarded friends can, by how many others hang.\npub(super) const RISE: [i32; 12] = {vz};\npub(super) const LEFT: [i32; 4] = {lo};\n'+f'pub(super) const STATES: usize = {off.get("kft",0)};\n'+'/// Terms of the exchange alone.\n#[inline(always)]\npub(super) fn exchange(n: &NodeBins, m: &MoveBins) -> i32 {\n    let at = |i: usize| CELLS[i] as i32;\n    0\n'+''.join(f'        + {x}\n' for x,ix in zip(move,ids) if x and 'e' in ix)+'}\n#[inline(always)]\npub(super) fn states(kind: usize, from: usize, to: usize) -> i32 {\n    '+('CELLS[STATES + (kind * 4 + from) * 4 + to] as i32' if 'kft' in off else 'let _ = (kind, from, to);\n    0')+'\n}\n\n')
    w('/// Log of what an error costs at this depth over what the move costs, 1/64 nat.\n#[inline(always)]\npub(super) fn worth(n: &NodeBins, m: &MoveBins) -> i32 {\n    WORTH[((n.depth as usize * 12 + m.pos as usize) * 5 + m.class as usize) * 4 + n.margin4 as usize] as i32\n}\n\n')
    for k,v in(('CELLS',cells),('WORTH',worth)):
        w(f'#[rustfmt::skip]\nstatic {k}: [i16; {len(v)}] = [\n'+''.join('    '+', '.join(map(str,v[i:i+24]))+',\n' for i in range(0,len(v),24))+'];\n')
