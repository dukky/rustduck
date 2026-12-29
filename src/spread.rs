//! Experiment spread-1228: scores as distributions. Offline tools only; play is not changed.
use super::*;
use std::collections::HashMap;
use std::rc::Rc;

pub(crate) fn handle(t: &[&str], b: &mut Board, e: &mut EngineState) {
    let mut j = crate::hugebox::HugeBox::new(EngineState::new());
    j.set_hash(64);
    match t[0] {
        "spdata" => data(t, b, e, &mut j),
        _ => live(t, b, e, &mut j),
    }
}

fn phase(b: &Board) -> i32 {
    crate::datagen::board_to_fen(b).split(' ').next().unwrap().chars().map(|c| match c.to_ascii_lowercase() { 'n' | 'b' => 1, 'r' => 2, 'q' => 4, _ => 0 }).sum()
}

/// spdata <roots> <part> <parts> <out> <first> <count>: errors of small searches in one tree against deep ones.
fn data(t: &[&str], b: &mut Board, e: &mut EngineState, j: &mut EngineState) {
    let (part, parts, first, count): (usize, usize, usize, usize) = (t[2].parse().unwrap(), t[3].parse().unwrap(), t[5].parse().unwrap(), t[6].parse().unwrap());
    let text = std::fs::read_to_string(t[1]).unwrap();
    let mut f = std::fs::File::create(t[4]).unwrap();
    for (i, line) in text.lines().enumerate().skip(first).take(count).filter(|x| x.0 % parts == part) {
        load(line, b, e);
        let mut r = Rng(i as u64 + 77);
        let mut o = String::new();
        let mut id = 0;
        grow1(b, i, 0, 0, 0, false, &mut r, e, j, &mut o, &mut id);
        f.write_all(o.as_bytes()).unwrap();
    }
}

#[allow(clippy::too_many_arguments)]
fn grow1(b: &mut Board, root: usize, ply: usize, par: usize, kind: usize, line: bool, r: &mut Rng, e: &mut EngineState, j: &mut EngineState, o: &mut String, id: &mut usize) {
    let me = *id;
    let mut ms = moves_of(b);
    if ms.is_empty() || crate::search::is_insufficient_material(b) { return; }
    *id += 1;
    let key = board_hash(b, &e.zobrist);
    let st = e.eval_cache.eval(b, key);
    e.clear_histories();
    let c = curve(b, r.next(), 12_000, e);
    let best = at(&c, 1000).1.unwrap();
    let cap = crate::search::is_capture_move(b, best) as i32;
    j.clear_histories();
    let d = curve(b, r.next(), 100_000, j);
    *o += &format!("{root} {me} {par} {ply} {kind} {} {cap} {} {} {} {st} {} {} {} C", b.is_in_check(b.side_to_move) as i32, phase(b), b.halfmove_clock, ms.len(), at(&d, 50_000).0, at(&d, 100_000).0, d.last().unwrap().1);
    for x in &c { *o += &format!(" {} {}", x.0, x.1); }
    *o += "\n";
    let mut kids = vec![best];
    ms.retain(|m| *m != best);
    let more = if line || ply >= 6 { 0 } else if ply == 0 { 2 } else if ply == 1 && kind < 2 { 1 } else { 0 };
    let mut tries = 0;
    while kids.len() <= more && !ms.is_empty() && tries < 12 {
        tries += 1;
        let m = ms.swap_remove(r.below(ms.len()));
        let u = b.make_move(m);
        let v = up(at(&curve(b, r.next(), 500, e), 500).0);
        b.undo_move(m, u);
        if v > at(&c, 1000).0 - 150 { kids.push(m); }
    }
    let go = ply < 2 || (ply < 6 && (line || (ply == 2 && kind == 0)));
    if !go { return; }
    for (k, m) in kids.into_iter().enumerate() {
        let u = b.make_move(m);
        grow1(b, root, ply + 1, me, k, ply >= 2, r, e, j, o, id);
        b.undo_move(m, u);
    }
}

const K: usize = 512;
const BINS: usize = 8;

#[derive(Clone)]
struct Sp {
    size: char, // o ordinary; c one size; f forecast; p true sizes; s true sizes shuffled; x true size and sign
    pick: char, // c credit, m one-step gain, q Baum-Smith step size, r random
    rho: f64,   // shared part of the error
    lam: f64,   // decay of the shared part per move of distance
    start: f64,
    split: f64,
    mul: f64,
    tau: f64,   // stop when the expected regret (win-chance points) is below this
    scale: f64,
    sure: bool, // third letter 'u': choose the surer of near-equal moves
    mix: f64,   // size 'n': rank correlation wanted; size 'd': share of the true size (in logs), the rest from the forecast
}

struct Noise { sh: Vec<f32>, eps: Vec<f32>, bin: Vec<u8> }

fn normals(r: &mut Rng) -> Vec<f32> {
    let mut v = Vec::with_capacity(K);
    while v.len() < K {
        let a = ((r.next() >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
        let c = (r.next() >> 11) as f64 / (1u64 << 53) as f64 * std::f64::consts::TAU;
        let q = (-2.0 * a.ln()).sqrt();
        v.push((q * c.cos()) as f32);
        v.push((q * c.sin()) as f32);
    }
    v
}

fn noise(parent: Option<&Noise>, arm: &Sp, r: &mut Rng) -> Rc<Noise> {
    let mut sh = normals(r);
    if let Some(p) = parent {
        let (l, m) = (arm.lam as f32, (1.0 - arm.lam * arm.lam).sqrt() as f32);
        for k in 0..K { sh[k] = l * p.sh[k] + m * sh[k]; }
    }
    let own = normals(r);
    let (a, c) = (arm.rho.sqrt() as f32, (1.0 - arm.rho).sqrt() as f32);
    let eps: Vec<f32> = (0..K).map(|k| a * sh[k] + c * own[k]).collect();
    let mut ord: Vec<usize> = (0..K).collect();
    ord.sort_by(|&x, &y| eps[x].total_cmp(&eps[y]));
    let mut bin = vec![0u8; K];
    for (q, &k) in ord.iter().enumerate() { bin[k] = (q * BINS / K) as u8; }
    Rc::new(Noise { sh, eps, bin })
}

fn winf(x: f32) -> f32 { 1.0 / (1.0 + (-x.clamp(-3000.0, 3000.0) / 300.0).exp()) }

/// Leaf facts for the forecast of the error's size.
#[derive(Clone, Default)]
struct Fact { st: i32, chk: i32, ph: i32, n: i32, deep: Option<i32> }

/// ln(size) = w . features; the first line of the file is the single size.
struct Fore { one: f64, w: Vec<f64> }

fn feats(x: &Node, f: &Fact) -> Vec<f64> {
    let d = x.leaf.depth.max(0) as f64;
    let v = x.val.clamp(-900, 900).abs() as f64 / 300.0;
    vec![1.0, d.min(20.0), (d - 5.0).max(0.0).min(15.0), (x.delta.min(200.0) + 1.0).ln(), v, v * v, ((x.val - f.st).abs().min(300) as f64 + 1.0).ln(), f.chk as f64, f.ph as f64 / 24.0, x.leaf.restricted as i32 as f64, x.guess as i32 as f64, (f.n.min(60) as f64 + 1.0).ln(), (x.spent as f64 + 1.0).ln().min(12.0)]
}

struct Ctx<'a> { fore: &'a Fore, deep: HashMap<String, i32>, dn: u64, dump: Option<&'a mut std::fs::File>, root: usize }

#[allow(clippy::too_many_arguments)]
fn learn(b: &mut Board, t: &Tree, i: usize, arm: &Sp, facts: &mut Vec<Fact>, e: &mut EngineState, j: &mut EngineState, cx: &mut Ctx) {
    let x = &t.n[i];
    while facts.len() <= i { facts.push(Fact::default()); }
    if x.fixed { facts[i].deep = Some(x.val); return; }
    let salt = 0x5EED_0000_1228u64.wrapping_mul(cx.root as u64 * 2 + 1);
    let base = board_hash(b, &e.zobrist);
    let (key, mut rep) = walk(b, base ^ salt, &x.path, e);
    let plain = board_hash(b, &e.zobrist);
    let mut f = Fact { st: e.eval_cache.eval(b, plain), chk: b.is_in_check(b.side_to_move) as i32, ph: phase(b), n: x.leaf.moves.len() as i32, deep: None };
    if arm.size != 'o' {
        let mut u: Vec<String> = x.leaf.moves.iter().map(|m| move_to_uci(*m)).collect();
        u.sort();
        let name = x.path.iter().map(|m| move_to_uci(*m)).collect::<Vec<_>>().join(" ") + "|" + &if x.leaf.restricted { u.join(" ") } else { String::new() };
        let need = "psxdn".contains(arm.size) || cx.dump.is_some();
        if need {
            let v = match cx.deep.get(&name) { Some(v) => *v, None => {
                j.clear_histories();
                j.tt.new_search();
                let mut s = bf_search(u64::MAX);
                let mut l = new_leaf(x.leaf.moves.clone());
                l.restricted = x.leaf.restricted;
                while l.depth < 40 && bf_deepen(b, key, &mut l, &mut s, j, &mut rep) { s.node_limit = cx.dn; }
                cx.deep.insert(name, l.score);
                l.score
            } };
            f.deep = Some(v);
        }
    }
    unwalk(b, &x.path, &mut rep);
    facts[i] = f;
}

/// Sizes of all leaves in cp (0 for settled ones) and the value each is centred on.
fn sizes(t: &Tree, facts: &[Fact], arm: &Sp, fore: &Fore) -> Vec<(f32, f32)> {
    let mut o = vec![(0.0f32, 0.0f32); t.n.len()];
    let mut lv = Vec::new();
    for (i, x) in t.n.iter().enumerate() {
        if x.kids.is_some() { continue; }
        let c = x.val as f32;
        o[i] = (0.0, c);
        if x.fixed { continue; }
        lv.push(i);
        let err = facts[i].deep.map_or(0.0, |d| (d.clamp(-3000, 3000) - x.val.clamp(-3000, 3000)) as f64);
        let guess = || fore.w.iter().zip(feats(x, &facts[i])).map(|(a, c)| a * c).sum::<f64>().clamp(0.0, 6.5);
        let s = match arm.size {
            'c' => fore.one,
            'f' => guess().exp(),
            'd' => (arm.mix * (err.abs() + 0.5).ln() + (1.0 - arm.mix) * guess()).exp(),
            'n' => {
                // A calibrated forecast from the log of the true size plus lasting noise of this leaf (moments from run tc).
                let (mu, var, k) = (3.62, 1.555, arm.mix * arm.mix);
                let mut r = Rng(i as u64 * 104_729 + 3);
                let g = normals(&mut r)[0] as f64 * (var * (1.0 / k - 1.0)).sqrt();
                (mu + k * ((err.abs() + 0.5).ln() + g - mu) + (1.0 - k) * var / 2.0).exp() * 1.25
            }
            'x' => { o[i].1 = c + err as f32; 0.0 }
            _ => err.abs(),
        };
        o[i].0 = (s * arm.mul) as f32;
    }
    if arm.size == 's' && lv.len() > 1 {
        // A fixed scramble of the leaves: each takes the size of its successor in a hashed order.
        lv.sort_by_key(|&i| Rng(i as u64 * 7919 + 13).next());
        let first = o[lv[0]].0;
        for k in 0..lv.len() - 1 { o[lv[k]].0 = o[lv[k + 1]].0; }
        o[*lv.last().unwrap()].0 = first;
    }
    o
}

/// K joint draws of the value of node `i`, side to move there.
fn draw(t: &Tree, i: usize, sg: f32, sz: &[(f32, f32)], nz: &[Rc<Noise>], out: &mut [Vec<f32>]) {
    let mut v = std::mem::take(&mut out[i]);
    v.resize(K, 0.0);
    match t.n[i].kids {
        None => { let (s, c) = sz[i]; for k in 0..K { v[k] = c + sg * s * nz[i].eps[k]; } }
        Some((a, z)) => {
            draw(t, a, -sg, sz, nz, out);
            for k in 0..K { v[k] = -out[a][k]; }
            if z != usize::MAX {
                draw(t, z, sg, sz, nz, out);
                for k in 0..K { v[k] = v[k].max(out[z][k]); }
            }
        }
    }
    out[i] = v;
}

struct View { regret: f64, leaf: Option<usize>, mv: Option<Move>, open: bool }

fn look(t: &Tree, facts: &[Fact], nz: &[Rc<Noise>], arm: &Sp, fore: &Fore, out: &mut Vec<Vec<f32>>, r: &mut Rng) -> View {
    let sz = sizes(t, facts, arm, fore);
    out.resize(t.n.len(), Vec::new());
    draw(t, 0, 1.0, &sz, nz, out);
    let opts = t.options();
    let v: Vec<Vec<f32>> = opts.iter().map(|&(i, c)| out[i].iter().map(|x| winf(if c { -x } else { *x })).collect()).collect();
    let mean: Vec<f64> = v.iter().map(|x| x.iter().map(|y| *y as f64).sum::<f64>() / K as f64).collect();
    let mv = |k: usize| { let x = &t.n[opts[k].0]; if opts[k].1 { x.path.last().copied() } else { x.leaf.best } };
    let ok = |k: usize| mv(k).is_some() && !(t.n[opts[k].0].guess && !opts[k].1);
    let m0 = (0..v.len()).filter(|&k| ok(k)).max_by(|&a, &c| mean[a].total_cmp(&mean[c])).unwrap_or(0);
    let top: Vec<usize> = (0..K).map(|k| (0..v.len()).fold(0, |a, i| if v[i][k] > v[a][k] { i } else { a })).collect();
    let regret = (0..K).map(|k| (v[top[k]][k] - v[m0][k]) as f64).sum::<f64>() / K as f64;
    let mut gain = vec![0.0f64; t.n.len()];
    let live: Vec<usize> = (0..t.n.len()).filter(|&i| t.n[i].kids.is_none() && !t.n[i].fixed && t.n[i].leaf.depth < 64).collect();
    // The leaf each draw's option value comes from.
    let trace = |mut i: usize, k: usize| { while let Some((a, z)) = t.n[i].kids { i = if z == usize::MAX || -out[a][k] >= out[z][k] { a } else { z }; } i };
    let mut on = vec![0u32; t.n.len()];
    for k in 0..K {
        let g = (v[top[k]][k] - v[m0][k]) as f64;
        for q in [top[k], m0] {
            let l = trace(opts[q].0, k);
            on[l] += 1;
            if g > 0.0 { gain[l] += g * (sz[l].0 * nz[l].eps[k]).abs() as f64; }
        }
    }
    if arm.pick != 'c' {
        for &l in &live {
            gain[l] = 0.0;
            if on[l] == 0 || sz[l].0 < 1.0 { continue; }
            let (n, bin) = (v.len(), &nz[l].bin);
            let mut s = vec![0.0f64; n * BINS];
            let mut tp = [0.0f64; BINS];
            for k in 0..K { let q = bin[k] as usize; for i in 0..n { s[i * BINS + q] += v[i][k] as f64; } tp[q] += v[top[k]][k] as f64; }
            let per = (K / BINS) as f64;
            let base = mean[m0];
            for q in 0..BINS {
                let m = (0..n).map(|i| s[i * BINS + q]).fold(0.0, f64::max) / per;
                gain[l] += if arm.pick == 'm' { m - s[m0 * BINS + q] / per } else { ((tp[q] / per - m) - regret).abs() };
                let _ = base;
            }
        }
    }
    let leaf = if arm.pick == 'r' { if live.is_empty() { None } else { Some(live[r.below(live.len())]) } } else {
        live.iter().copied().filter(|&l| gain[l] > 1e-9).max_by(|&a, &c| (gain[a] / t.n[a].cost.max(30.0)).total_cmp(&(gain[c] / t.n[c].cost.max(30.0))))
    };
    // The other moves look best but none of them has been searched yet: search them now.
    let all = (0..v.len()).fold(0, |a, i| if mean[i] > mean[a] { i } else { a });
    let open = !opts[all].1 && t.n[opts[all].0].leaf.moves.len() > 1;
    let leaf = if open { Some(opts[all].0) } else { leaf };
    let mut m0 = m0;
    if arm.sure {
        // Near-equal moves (within one point): play the surer one.
        let sd = |k: usize| v[k].iter().map(|y| (*y as f64 - mean[k]).powi(2)).sum::<f64>();
        m0 = (0..v.len()).filter(|&k| ok(k) && mean[k] >= mean[m0] - 0.01).min_by(|&a, &c| sd(a).total_cmp(&sd(c))).unwrap_or(m0);
    }
    View { regret, leaf, mv: if v.is_empty() { None } else { mv(m0) }, open }
}

#[allow(clippy::too_many_arguments)]
fn play(b: &mut Board, salt: u64, budget: u64, arm: &Sp, r: &mut Rng, e: &mut EngineState, j: &mut EngineState, cx: &mut Ctx) -> (Option<Move>, u64, usize, f64) {
    let limit = (budget as f64 * arm.scale) as u64;
    if arm.size == 't' {
        // Today's clock rule with nodes for time: soft target `start` x budget, hard limit three times that.
        let soft = limit as f64 * arm.start;
        let key = board_hash(b, &e.zobrist) ^ salt;
        e.clear_histories();
        e.tt.new_search();
        let mut s: Search = bf_search((soft * 3.0) as u64);
        let root = Node { path: vec![], leaf: new_leaf(moves_of(b)), kids: None, val: 0, spent: 0, cost: 30.0, delta: 0.0, fixed: false, guess: false };
        let mut t = Tree { n: vec![root] };
        let mut stable = 0;
        loop {
            let (m, v) = (t.n[0].leaf.best, t.n[0].leaf.score);
            if t.n[0].leaf.depth >= 64 || !step(b, key, &mut t, 0, &mut s, e) { break }
            let x = &t.n[0].leaf;
            stable = if x.best != m { 0 } else { stable + 1 };
            let mut target = soft * [1.5, 1.2, 1.0, 0.85, 0.7][stable.min(4)];
            if x.depth >= 4 && x.score < v - crate::tunables::score_drop_margin() { target *= crate::tunables::score_drop_extend_pct() as f64 / 100.0; }
            if x.depth >= 8 {
                let p = &e.search_params;
                let frac = s.root_nodes[crate::search::root_node_index(x.best.unwrap())] * 100 / s.nodes;
                target *= (p.node_tm_base.saturating_sub(frac) * p.node_tm_scale / 100) as f64 / 100.0;
            }
            if s.nodes as f64 >= target { break }
        }
        return (t.n[0].leaf.best, s.nodes, 1, 0.0);
    }
    if arm.size == 'o' {
        let a = super::Arm { rule: 'o', start: 1.0, split: 1.0, sigma: 1.0, gap: 0, safe: false, scale: arm.scale };
        let x = super::play(b, salt, budget, &a, r, e);
        return (x.0, x.1, x.2, 0.0);
    }
    const GAP: i32 = 40;
    let rootkey = board_hash(b, &e.zobrist) ^ salt;
    e.clear_histories();
    e.tt.new_search();
    let mut s: Search = bf_search(limit);
    let root = Node { path: vec![], leaf: new_leaf(moves_of(b)), kids: None, val: 0, spent: 0, cost: 30.0, delta: 0.0, fixed: false, guess: false };
    let mut t = Tree { n: vec![root] };
    let (start, split) = ((limit as f64 * arm.start) as u64, (limit as f64 * arm.split) as u64);
    let mut nz = vec![noise(None, arm, r)];
    let mut facts = vec![Fact::default()];
    let mut out = Vec::new();
    let mut last = View { regret: 1.0, leaf: None, mv: None, open: false };
    while s.nodes < start { if t.n[0].leaf.depth >= 64 || !step(b, rootkey, &mut t, 0, &mut s, e) { break } }
    if t.n[0].leaf.best.is_none() || t.n[0].leaf.moves.len() < 2 { return (t.n[0].leaf.best.or(Some(t.n[0].leaf.moves[0])), s.nodes, 1, 0.0); }
    learn(b, &t, 0, arm, &mut facts, e, j, cx);
    if arm.pick == 'o' {
        // The ordinary search with the same knowledge and the same stopping rule.
        let mut regret = 1.0;
        while s.nodes < limit && t.n[0].leaf.depth < 64 {
            let (x, m) = (&t.n[0], t.n[0].leaf.best.unwrap());
            let mut l = new_leaf(x.leaf.moves.clone());
            l.moves.retain(|y| *y != m);
            l.restricted = true;
            l.depth = x.leaf.depth;
            let v = x.leaf.score;
            let (key, mut rep) = walk(b, rootkey, &[m], e);
            let mut k = new_leaf(moves_of(b));
            let fixed = terminal(b, &k.moves, &rep, key);
            unwalk(b, &[m], &mut rep);
            k.depth = l.depth;
            let nd = |path, leaf, val, fixed, guess| Node { path, leaf, kids: None, val, spent: x.spent, cost: x.cost, delta: x.delta, fixed, guess };
            let mut top = nd(vec![], new_leaf(vec![]), v, false, false);
            top.kids = Some((1, 2));
            top.leaf.best = Some(m);
            let q = Tree { n: vec![top, nd(vec![m], k, fixed.unwrap_or(up(v)), fixed.is_some(), false), nd(vec![], l, v - GAP, false, true)] };
            let mut fa = vec![Fact::default(); 3];
            learn(b, &q, 1, arm, &mut fa, e, j, cx);
            learn(b, &q, 2, arm, &mut fa, e, j, cx);
            while nz.len() < 3 { let n = noise(Some(&nz[0]), arm, r); nz.push(n); }
            regret = look(&q, &fa, &nz, arm, cx.fore, &mut out, r).regret;
            if regret * 100.0 < arm.tau { break }
            if !step(b, rootkey, &mut t, 0, &mut s, e) { break }
        }
        return (t.n[0].leaf.best, s.nodes, 1, regret);
    }
    let mut turns = 0;
    while s.nodes < limit && t.n.len() < 3000 && turns < 5000 {
        turns += 1;
        let i = if t.n.len() == 1 { 0 } else {
            last = look(&t, &facts, &nz, arm, cx.fore, &mut out, r);
            if last.regret * 100.0 < arm.tau && !last.open { break }
            match last.leaf {
                Some(l) => l,
                None if arm.tau >= 0.0 => break,
                None => { let l = t.principal(); if t.n[l].fixed || t.n[l].leaf.depth >= 64 { break } l }
            }
        };
        let x = &t.n[i];
        if x.leaf.best.is_some() && !x.guess && (x.spent >= split || i == 0 || last.open) && x.path.len() < 40 {
            let m = x.leaf.best.unwrap();
            let (d, v, cost, delta) = (x.leaf.depth, x.leaf.score, x.cost, x.delta);
            let restpath = x.path.clone();
            let mut path = restpath.clone();
            path.push(m);
            let mut rest: Vec<Move> = x.leaf.moves.clone();
            rest.retain(|y| *y != m);
            let was = x.leaf.restricted;
            let (key, mut rep) = walk(b, rootkey, &path, e);
            let mv = moves_of(b);
            let fixed = terminal(b, &mv, &rep, key);
            unwalk(b, &path, &mut rep);
            let mut l = new_leaf(mv);
            l.depth = d - 1;
            l.score = up(v);
            t.n.push(Node { path, leaf: l, kids: None, val: fixed.unwrap_or(up(v)), spent: split / 2, cost: cost * 0.7, delta, fixed: fixed.is_some(), guess: false });
            let a = t.n.len() - 1;
            let nn = noise(Some(&nz[i]), arm, r); nz.push(nn);
            learn(b, &t, a, arm, &mut facts, e, j, cx);
            let z = if rest.is_empty() { usize::MAX } else {
                let mut l = new_leaf(rest);
                l.restricted = true;
                l.depth = (d - 1).max(0);
                l.score = v - GAP;
                t.n.push(Node { path: restpath, leaf: l, kids: None, val: v - GAP, spent: 0, cost, delta, fixed: false, guess: true });
                let z = t.n.len() - 1;
                let nn = if was { nz[i].clone() } else { noise(Some(&nz[i]), arm, r) };
                nz.push(nn);
                learn(b, &t, z, arm, &mut facts, e, j, cx);
                z
            };
            t.n[i].kids = Some((a, z));
            for q in [a, z] { if q != usize::MAX { dump(&t, q, &facts, cx, 'S'); } }
            continue;
        }
        if !step(b, rootkey, &mut t, i, &mut s, e) { break }
        dump(&t, i, &facts, cx, 'T');
    }
    last = View { mv: look(&t, &facts, &nz, arm, cx.fore, &mut out, r).mv, ..last };
    if cx.dump.is_some() {
        for i in 0..t.n.len() { if t.n[i].kids.is_none() && !t.n[i].fixed { dump(&t, i, &facts, cx, 'E'); } }
    }
    (last.mv, s.nodes, t.n.len(), last.regret)
}

fn dump(t: &Tree, i: usize, facts: &[Fact], cx: &mut Ctx, k: char) {
    let x = &t.n[i];
    let (Some(f), Some(d)) = (cx.dump.as_mut(), facts[i].deep) else { return };
    if x.fixed { return; }
    let w: Vec<String> = feats(x, &facts[i]).iter().map(|v| format!("{v:.3}")).collect();
    let p: Vec<String> = x.path.iter().map(|m| move_to_uci(*m)).collect();
    writeln!(f, "{k} {} {i} {} {} {} {} {}", cx.root, x.leaf.depth, x.val, d, w.join(" "), if p.is_empty() { "-".into() } else { p.join("/") }).unwrap();
}

/// splive <roots> <part> <parts> <out> <budget> <judge nodes> <first> <count> <forecast file> <deep nodes> <dump|-> <arms...>
/// Output a line: root | arm: move loss nodes tree regret | ...
fn live(t: &[&str], b: &mut Board, e: &mut EngineState, j: &mut EngineState) {
    let (part, parts): (usize, usize) = (t[2].parse().unwrap(), t[3].parse().unwrap());
    let (budget, jn): (u64, u64) = (t[5].parse().unwrap(), t[6].parse().unwrap());
    let (first, count): (usize, usize) = (t[7].parse().unwrap(), t[8].parse().unwrap());
    let ft = std::fs::read_to_string(t[9]).unwrap();
    let mut ls = ft.lines().map(|l| l.split_whitespace().map(|x| x.parse::<f64>().unwrap()).collect::<Vec<_>>());
    let fore = Fore { one: ls.next().unwrap()[0], w: ls.next().unwrap() };
    let mut df = if t[11] == "-" { None } else { Some(std::fs::File::create(t[11]).unwrap()) };
    let arms: Vec<Sp> = t[12..].iter().map(|a| {
        let p: Vec<&str> = a.split(',').collect();
        let g = |i: usize| p[i].parse::<f64>().unwrap();
        let mut c = p[0].chars();
        Sp { size: c.next().unwrap(), pick: c.next().unwrap(), sure: c.next() == Some('u'), rho: g(1), lam: g(2), start: g(3), split: g(4), mul: g(5), tau: g(6), scale: g(7), mix: if p.len() > 8 { g(8) } else { 1.0 } }
    }).collect();
    let text = std::fs::read_to_string(t[1]).unwrap();
    let mut f = std::fs::File::create(t[4]).unwrap();
    for (i, line) in text.lines().enumerate().skip(first).take(count).filter(|x| x.0 % parts == part) {
        load(line, b, e);
        let fall = moves_of(b)[0];
        let mut cx = Ctx { fore: &fore, deep: HashMap::new(), dn: t[10].parse().unwrap(), dump: df.as_mut(), root: i };
        let got: Vec<(Move, u64, usize, f64)> = arms.iter().enumerate().map(|(k, a)| {
            // Every arm needs its own salt: with a shared one a later arm finds the hash entries of an earlier one.
            let salt = Rng(i as u64 * 1000 + k as u64 + 100).next();
            let mut r = Rng(i as u64 * 1000 + 1);
            let (m, n, z, g) = play(b, salt, budget, a, &mut r, e, j, &mut cx);
            (m.unwrap_or(fall), n, z, g)
        }).collect();
        let mut uniq: Vec<Move> = Vec::new();
        for g in &got { if !uniq.contains(&g.0) { uniq.push(g.0); } }
        let mut val = vec![0.0; uniq.len()];
        if uniq.len() > 1 {
            for (k, m) in uniq.iter().enumerate() {
                j.clear_histories();
                let u = b.make_move(*m);
                let c = curve(b, Rng(i as u64 * 31 + 5).next(), jn, j);
                b.undo_move(*m, u);
                val[k] = win(-c.last().unwrap().1);
            }
        }
        let mut o = format!("{i}");
        // The judged value itself, so that arms of different runs can be compared.
        for g in &got {
            let k = uniq.iter().position(|m| *m == g.0).unwrap();
            o += &format!(" | {} {:.5} {} {} {:.5}", move_to_uci(g.0), val[k], g.1, g.2, g.3);
        }
        writeln!(f, "{o}").unwrap();
    }
}
