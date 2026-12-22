# Applied on top of census.py: outcome of late moves by child depth and predicted gap; read with an.py

p='src/search.rs'; s=open(p).read()
def rep(a,b):
    global s
    c=s.count(a); assert c==1,(c,a[:90]); s=s.replace(a,b)
rep("macro_rules! w {","""/// Predictor census: H[kind][child depth 0..11][gap bucket 0..31][count, nodes, raised, instant]
pub(crate) static mut HP: [[[[u64; 4]; 32]; 12]; 4] = [[[[0; 4]; 32]; 12]; 4];
pub(crate) static mut DT: [[[i32; 64]; 6]; 64] = [[[0; 64]; 6]; 64];
pub(crate) static mut EX: [u64; 16] = [0; 16];
pub(crate) static mut ERR: [[i64; 4]; 4] = [[0; 4]; 4];
macro_rules! ex { ($k:expr) => { unsafe { EX[$k] += 1 } }; }
macro_rules! w {""")
# exits
rep("                Bound::Exact => return tt_score,\n                Bound::Lower if tt_score >= beta => return tt_score,\n                Bound::Upper if tt_score <= alpha => return tt_score,","                Bound::Exact => { ex!(1); return tt_score }\n                Bound::Lower if tt_score >= beta => { ex!(1); return tt_score }\n                Bound::Upper if tt_score <= alpha => { ex!(1); return tt_score }")
rep("            if se - margin >= beta {\n","            if se - margin >= beta {\n                ex!(2);\n")
rep("            if se + margin <= alpha {\n                return qui","            if se + margin <= alpha {\n                ex!(3);\n                return qui")
rep("            if score >= beta {\n                // A mate found","            if score >= beta {\n                ex!(4);\n                // A mate found")
rep("                Bound::Exact => return tt_score.max(floor),","                Bound::Exact => { ex!(5); return tt_score.max(floor) }")
rep("                Bound::Lower if tt_score >= beta => return tt_score.max(floor),","                Bound::Lower if tt_score >= beta => { ex!(5); return tt_score.max(floor) }")
rep("                Bound::Upper if tt_score <= alpha => return tt_score.max(floor),","                Bound::Upper if tt_score <= alpha => { ex!(5); return tt_score.max(floor) }")
# predictor
rep("        let (mn0, mw) = (search.nodes, unsafe { W });\n","""        let (mn0, mw) = (search.nodes, unsafe { W });
        let pr_alpha = alpha;
        let mut pr_cd = 99;
""")
rep("            let reduced_depth = (depth - 1 - reduction).max(0);\n","            let reduced_depth = (depth - 1 - reduction).max(0);\n            pr_cd = reduced_depth;\n")
rep("""        if score > best {
            best = score;
            best_move = Some(mv);""","""        if let (Some(se), Some(_)) = (static_eval, corr_eval) {
            // `board` is the parent again here; the child eval comes from its stack slot
            let ce = search.static_evals[ply + 1];
            if node_null && idx > 0 && !gives_check && pr_cd < 12 && mv.promotion().is_none() {
                let from = mv.from() as usize; let to = mv.to() as usize;
                let kind = mover_kind(board, mv);
                let cap = board.squares[to].map_or(0, |p| piece_value(p.kind));
                let d = unsafe { &mut DT[from][kind][to] };
                let n = search.nodes - mn0;
                let k = if quiet { 0 } else { 2 };
                for (j, pred) in [(k, se + cap), (k + 1, se + cap + if quiet { *d / 16 } else { 0 })] {
                    let g = ((pred - pr_alpha).div_euclid(25) + 20).clamp(0, 31) as usize;
                    let h = unsafe { &mut HP[j][pr_cd as usize][g] };
                    h[0] += 1; h[1] += n; h[2] += (score > pr_alpha) as u64; h[3] += (n == 1) as u64;
                    if quiet && ce != NO_EVAL { let e = (-ce - pred) as i64; if e.abs() < 1000 { unsafe { ERR[j][0] += 1; ERR[j][1] += e; ERR[j][2] += e * e; } } }
                }
                if quiet && ce != NO_EVAL { *d += ((-ce - se).clamp(-200, 200) * 16 - *d) / 8; }
            }
        }
        if score > best {
            best = score;
            best_move = Some(mv);""")
# reset child's slot before search so stale evals are not read
rep("        let pr_alpha = alpha;\n","        let pr_alpha = alpha;\n        if ply + 1 < MAX_PLY { search.static_evals[ply + 1] = NO_EVAL; }\n")
open(p,'w').write(s)
p='src/main.rs'; s=open(p).read()
rep('                println!("W {:?}"','                println!("EX {:?}", *std::ptr::addr_of!(search::EX));\n                println!("ERR {:?}", *std::ptr::addr_of!(search::ERR));\n                for j in 0..4 { for d in 0..12 { println!("HP {j} {d} {:?}", (*std::ptr::addr_of!(search::HP))[j][d]); } }\n                println!("W {:?}"')
open(p,'w').write(s)
