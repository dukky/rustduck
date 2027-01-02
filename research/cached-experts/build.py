"""Replay the original sibling rows through the historical quantised head."""
from pathlib import Path
import sys

d=Path(sys.argv[1]) / "src"
def edit(file,old,new):
    p=d/file
    t=p.read_text()
    assert t.count(old)==1, old
    p.write_text(t.replace(old,new))

edit("main.rs","spawn(uci_main)","spawn(components)")
edit("main.rs","mod datagen;",'mod datagen;\ninclude!("../components.rs");')
edit("rel/slow.rs","    let occ = b.occ_all();",'''    let mode=crate::SUBSET.get();
    if mode==1 {return more}
    let occ=b.occ_all();
    let pawns=b.pieces[0][0]|b.pieces[1][0];
    let white=b.pieces[0].iter().fold(0,|x,y|x|y);
    let minor=b.pieces[0][1]|b.pieces[0][2]|b.pieces[1][1]|b.pieces[1][2];''')
edit("rel/slow.rs","                    let id = 3 *",'''                    let ends=(1u64<<s)|(1u64<<f);
                    // Pairs of pawns were already excluded. With two matching
                    // officer groups put the term in that group's pawn module.
                    let split=|left:u64| {
                        let right=occ & !pawns & !left;
                        if ends & left == 0 {pawns|right}
                        else if ends & right==0 {pawns|left}
                        else {occ & !pawns}
                    };
                    let occ=match mode {
                        0=>occ,
                        2=>0,
                        3=>pawns,
                        4=>split(white & !pawns),
                        5=>split(minor),
                        6=>if ends&pawns==0 {occ & !pawns} else {
                            let class=|bit:u64| (if bit&white!=0{white}else{occ & !white}) &
                                (if bit&pawns!=0{pawns}else{!pawns});
                            class(1<<s)|class(1<<f)
                        },
                        7=>if ends&pawns==0 {occ & !pawns} else {pawns},
                        _=>unreachable!(),
                    };
                    let id = 3 *''')
edit("rel/slow.rs","            let (mut rows, mut m)",'''            if mode>=8 {
                let root=crate::START.get();
                let by_kind=mode==9 || mode==10;
                let group=|i:usize|if i%384<64 {0} else if by_kind {1+(i%384>=192)as usize} else {1+i/384};
                let mut old=Vec::new();
                for c in 0..2 {
                    for k in 0..6{
                        let mut pieces=root[p^c][k];
                        while pieces!=0{
                            let s=pieces.trailing_zeros()as usize;
                            pieces&=pieces-1;
                            old.push((c*384+k*64+(s^turn),s));
                        }
                    }
                }
                let mut origin=0;
                for &(_,s) in &old{origin|=1u64<<s;}
                let mut sum=[0i16;2*C];
                let mut add=|(i,s):(usize,usize),(j,f):(usize,usize),o:u64,sign:i16|{
                    if i==j || i%384<64 && j%384<64{return}
                    let (a,e)=(i.min(j),i.max(j));
                    let id=3*(a*(2*MEN-1-a)/2+e-a-1)+(BETWEEN[s][f]&o).count_ones().min(2)as usize;
                    assert!(LIST==0);
                    for (v,&w) in sum.iter_mut().zip(t.w[id].iter()){*v+=sign*w as i16;}
                };
                let group_occ=|g:usize|men[..n].iter().filter(|&&(a,_)|group(a)==g).fold(0u64,|x,&(_,s)|x|(1<<s));
                let occs=[group_occ(0),group_occ(1),group_occ(2)];
                // Extra exact pair of groups only for the hybrid arms.
                let combined=|x,y| (mode==10 && x+y==1) || (mode==11 && x!=0 && y!=0);
                for i in 0..n{
                    let x=group(men[i].0);
                    for &other in &men[i+1..n]{
                        let y=group(other.0);
                        if x==y || combined(x,y){add(men[i],other,occs[x]|occs[y],1);}
                    }
                    for &other in &old{
                        let y=group(other.0);
                        if x!=y && !combined(x,y){add(men[i],other,origin,1);}
                    }
                }
                for (i,&a) in old.iter().enumerate(){
                    let x=group(a.0);
                    for &e in &old[i+1..]{
                        let y=group(e.0);
                        if x!=y && !combined(x,y){add(a,e,origin,-1);}
                    }
                }
                out[p]=unsafe{*more[p]};
                for (&x,&l) in sum.iter().zip(&t.to){out[p].0[l]=out[p].0[l].saturating_add(x);}
                continue;
            }
            let (mut rows, mut m)''')
