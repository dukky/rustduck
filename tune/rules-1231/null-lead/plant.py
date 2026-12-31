p='src/search.rs'; s=open(p).read()
def rep(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
rep('''    if allow_null && excluded.is_none() && depth >= 3 && !in_check && beta - alpha <= 1 {
        let side_c''','''    let mut probe: Option<(i32, String)> = None;
    if allow_null && excluded.is_none() && depth_in >= 7 && !in_check && beta - alpha <= 1 && beta.abs() < 20_000 && ns::due(key, search.nodes) {
        let p = &engine.search_params;
        let red = (p.null_reduction_base_1024 + depth * p.null_reduction_depth_1024) / crate::tunables::LMR_ONE;
        let side_pcs = &board.bb.pieces[color_index(board.side_to_move)];
        if depth - 1 - red >= 1 && (side_pcs[1] | side_pcs[2] | side_pcs[3] | side_pcs[4]) != 0 && static_eval.is_some_and(|se| se >= beta + crate::tunables::nmp_eval_margin()) {
            let lead = static_eval.unwrap() - beta;
            let what = format!("{} {} {} {} {}", key, depth, depth - 1 - red, lead, cut_node as i32);
            // The truth: the node searched without a null move.
            if ns::fork_child() {
                let n = search.nodes;
                let v = negamax_body(board, depth_in, alpha, beta, ply, search, engine, rep_stack, key, prev_move, false, known_in_check, cut_node);
                ns::leave(&format!("{what} T {} {}", (v >= beta) as i32, search.nodes - n));
            }
            for k in 0..=(depth - 1 - red).min(5) {
                if ns::fork_child() { probe = Some((k, what)); break; }
            }
        }
    }
    let nodes_at_null = search.nodes;
    if allow_null && excluded.is_none() && depth >= 3 && !in_check && beta - alpha <= 1 {
        let side_c''')
rep("crate::tunables::LMR_ONE + gap_plies;","crate::tunables::LMR_ONE + gap_plies + probe.as_ref().map_or(0, |x| x.0);")
rep('''            rep_stack.pop();
            search.null_idx = null_idx_before;
''','''            if let Some((k, what)) = probe {
                ns::leave(&format!("{what} {k} {} {}", (score >= beta) as i32, search.nodes - nodes_at_null));
            }
            rep_stack.pop();
            search.null_idx = null_idx_before;
''')
rep('''    // Children searched before the move loop (null move, ProbCut) inherit the
''','''    let depth_in = depth;
    // Children searched before the move loop (null move, ProbCut) inherit the
''')
s+='''
/// Scratch study: each probe runs in a copy of the process.
mod ns {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    extern "C" { fn fork() -> i32; fn waitpid(p: i32, s: *mut i32, o: i32) -> i32; fn _exit(c: i32) -> !; fn write(f: i32, b: *const u8, n: usize) -> isize; }
    static COPY: AtomicBool = AtomicBool::new(false);
    pub fn due(key: u64, nodes: u64) -> bool {
        !COPY.load(Relaxed) && nodes > 5000 && (key ^ nodes.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 20 & 15 == 0
    }
    pub fn fork_child() -> bool {
        unsafe {
            let p = fork();
            if p == 0 { COPY.store(true, Relaxed); return true; }
            waitpid(p, std::ptr::null_mut(), 0);
        }
        false
    }
    pub fn leave(line: &str) -> ! {
        let l = format!("NULL {line}\\n");
        unsafe { write(2, l.as_ptr(), l.len()); _exit(0) }
    }
}
'''
open(p,'w').write(s)
