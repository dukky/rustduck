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
                    let has_p=ends&pawns!=0;
                    let with_minor=ends&minor!=0;
                    let kings=b.pieces[0][5]|b.pieces[1][5];
                    let keep=match mode{
                        2|3|4=>has_p,
                        5|6=>!has_p,
                        7=>has_p && with_minor,
                        8=>has_p && ends&kings!=0,
                        9=>has_p && !with_minor && ends&kings==0,
                        _=>true,
                    };
                    if !keep {continue;}
                    let occ=match mode {
                        3|7|8|9=>pawns,
                        4=>0,
                        6=>occ & !pawns,
                        10=>if has_p {pawns} else {occ & !pawns},
                        11=>if has_p {pawns} else {occ},
                        _=>occ,
                    };
                    let id = 3 *''')