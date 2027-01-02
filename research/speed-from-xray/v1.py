import sys; sys.path.insert(0,'WORKDIR'); from var import *
def a2(d):
    rep(d+'/src/search.rs','    engine.eval_cache.prefetch(child);\n','')
    rep(d+'/src/search.rs','    let corr_idx = (!in_check).then(|| CorrIdx::new(board, prev_move));\n    let raw_static_eval = corr_idx.map(|ci| {\n','    if tt_entry.is_none() { engine.eval_cache.prefetch(key); }\n    let corr_idx = (!in_check).then(|| CorrIdx::new(board, prev_move));\n    let raw_static_eval = corr_idx.map(|ci| {\n',2)
def b1(d):
    p=d+'/src/rel.rs'
    s=open(p).read(); a=s.index("/// `FROM` with the byte its first row starts at."); b=s.index("impl Changes {")
    s=s[:a]+'''/// What `Changes::rows` needs of `FROM`, in 4 KB in place of 16: the squares an attacker reaches, by kind (6 for a black
/// pawn) and square, and how many pairs come before its first one among those of its colour.
static REACHES: [[u64; 64]; 7] = {
    let mut t = [[0; 64]; 7];
    let mut i = 0;
    while i < 7 * 64 {
        t[i / 64][i % 64] = if i / 64 == 6 { FROM[8][i % 64].reach } else { FROM[i / 64][i % 64].reach };
        i += 1;
    }
    t
};
static PAIRS_BEFORE: [[u16; 64]; 7] = {
    let mut t = [[0; 64]; 7];
    let mut i = 0;
    while i < 7 * 64 {
        t[i / 64][i % 64] = if i / 64 == 6 { (FROM[8][i % 64].row / 10) as u16 - PAIRS as u16 } else { (FROM[i / 64][i % 64].row / 10) as u16 };
        i += 1;
    }
    t
};
/// By code and perspective: the place in these, and the byte where that colour's rows start.
const SORT: [[(u16, u32); 2]; 16] = {
    let mut t = [[(0, 0); 2]; 16];
    let mut i = 0;
    while i < 32 {
        let c = (i / 2) ^ 8 * (i % 2);
        t[i / 2][i % 2] = ((if c == 8 { 6 } else if c % 8 < 6 { c % 8 } else { 0 }) as u16 * 64, (c / 8 * PAIRS * 10 * COLS) as u32);
        i += 1;
    }
    t
};

'''+s[b:]
    for x,y in [('''        // Black sees the other colour, and the board turned.
        let seen = [flip[0], flip[1] | 8 << 6];
''',''),('''                    let f = &FROM_BYTE[((*e).from as usize ^ seen[p]) & (16 * 64 - 1)];
                    let nth = (f.reach & !(!0u64 << (v ^ flip[p] & 63))).count_ones();
                    let at = f.row + nth * 10 * COLS as u32 + victim[p];
''','''                    let (kind, colour) = sort[p];
                    let i = kind as usize | (*e).from as usize % 64 ^ flip[p];
                    let nth = (REACHES.as_flattened().get_unchecked(i) & !(!0u64 << (v ^ flip[p] & 63))).count_ones();
                    let at = colour + (*PAIRS_BEFORE.as_flattened().get_unchecked(i) as u32 + nth) * 10 * COLS as u32 + victim[p];
'''),('''                let victim = &BY_VICTIM[codes[v] as usize & 15];
                for p in 0..2 {''','''                let victim = &BY_VICTIM[codes[v] as usize & 15];
                let sort = &SORT[(*e).from as usize >> 6 & 15];
                for p in 0..2 {''')]:
        assert s.count(x)==1,x; s=s.replace(x,y)
    open(p,'w').write(s)
variant('a2',a2); variant('b1',b1); variant('main')
