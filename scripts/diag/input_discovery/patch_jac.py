"""patch_jac.py ENGINE_DIR: adds `discover jac IN OUT K` (study branch; also applied to a v1.1 checkout)."""
import sys, os
d = sys.argv[1] + "/src/"
rel = os.path.exists(d + "rel.rs")
s = open(d + "nnue_head.rs").read()
if "fn slope" not in s:
    s += '''
/// The head's value in centipawns, and its slope in every accumulator lane of both sides (`acc[0]`: side to move), per unit of the lane.
pub(crate) fn slope(net: &HeadNet, b: usize, acc: [&[i16; H]; 2]) -> (f32, [Vec<f32>; 2]) {
    let mut x = Input::new([0; N_IN]);
    let mut nnz = [0u16; NNZ_BUF];
    let n = scalar::activate(acc[0], &mut x.0[..HALF], 0, &mut nnz, 0);
    let n = scalar::activate(acc[1], &mut x.0[HALF..], HALF / 4, &mut nnz, n);
    let z = scalar::l1(net, b, &x, &nnz[..n]);
    let g: Vec<f32> = (0..H1).map(|k| {
        let (mut p, mut m) = (z, z);
        p[k] += 200;
        m[k] -= 200;
        (net.rest(b, &p) - net.rest(b, &m)) / 400. * super::SCALE as f32
    }).collect();
    let w = &net.w1[b].0;
    let out = [0, 1].map(|side| {
        let a = acc[side];
        let mut j = vec![0f32; H];
        for i in 0..HALF {
            let p = side * HALF + slot(i);
            let dx: f32 = (0..H1).map(|k| g[k] * w[p / 4 * H1 * 4 + k * 4 + p % 4] as f32).sum();
            let (u, v) = (a[lane(i)] as i32, a[lane(i + HALF)] as i32);
            if (1..255).contains(&u) { j[lane(i)] = dx * v.clamp(0, 255) as f32 / 512.; }
            if (1..255).contains(&v) { j[lane(i + HALF)] = dx * u.clamp(0, 255) as f32 / 512.; }
        }
        j
    });
    (net.rest(b, &z) * super::SCALE as f32, out)
}
'''
    open(d + "nnue_head.rs", "w").write(s)
s = open(d + "nnue.rs").read()
if "fn slope" not in s:
    plus = '''let rel = self.rel.borrow();
        let r = rel.sums(self.top);
        let v = [r[0].plus(&accs[self.top].v[0]), r[1].plus(&accs[self.top].v[1])];''' if rel else "let v = accs[self.top].v;"
    a = "    /// Score from the side to move's point of view, in centipawns, for a\n"
    if a not in s:
        a = "    /// Compute the accumulator of the current ply where it is missing."
    assert s.count(a) == 1
    s = s.replace(a, f'''    /// `head::slope` at the current position (evaluate it first).
    pub(crate) fn slope(&self, stm: Color, pieces: u32) -> (f32, [Vec<f32>; 2]) {{
        self.materialise();
        let accs = self.accs.borrow();
        {plus}
        let (us, them) = (stm as usize, 1 - stm as usize);
        head::slope(self.net.head.as_ref().unwrap(), bucket(pieces), [&v[us], &v[them]])
    }}

''' + a)
    open(d + "nnue.rs", "w").write(s)
s = open(d + "discover.rs").read()
if '"jac"' not in s:
    s = s.replace('''        "hits" => {''', '''        "jac" => jac(a[2], a[3], a[4].parse().unwrap()),
        "hits" => {''')
    s += '''
/// `discover jac <fens> <out> <k>`: per position the slope of the net's output in the accumulator, both sides, in its `k`
/// largest principal directions (f32, side to move's `k`, then the other side's).
fn jac(input: &str, out: &str, k: usize) {
    let e = engine();
    let mut b = Board::new();
    b.attach_nnue(e.active_net());
    let text = std::fs::read_to_string(input).unwrap();
    let fens: Vec<&str> = text.lines().map(|l| l.split(';').next().unwrap()).collect();
    let mut worst = 0f32;
    let mut at = |f: &str| {
        b.set_fen(f);
        let v = eval::eval_for_side(&b);
        let (y, j) = b.nnue.as_ref().unwrap().slope(b.side_to_move, b.bb.occ_all().count_ones());
        worst = worst.max((y / 2. - v as f32).abs());
        j
    };
    let mut m: Vec<Vec<f32>> = vec![];
    for f in fens.iter().step_by(fens.len().div_ceil(6000)) { m.extend(at(f)); }
    let h = m[0].len();
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let total: f32 = m.iter().map(|r| dot(r, r)).sum();
    let mut q: Vec<Vec<f32>> = (0..k).map(|i| (0..h).map(|l| (mix((i * h + l) as u64 + 1) as i64 as f64 / i64::MAX as f64) as f32).collect()).collect();
    for _ in 0..12 {
        let mut n = vec![vec![0f32; h]; k];
        for r in &m { for i in 0..k { let c = dot(r, &q[i]); n[i].iter_mut().zip(r).for_each(|(a, b)| *a += c * b); } }
        for i in 0..k {
            for j in 0..i { let c = dot(&n[i], &n[j]); let o = n[j].clone(); n[i].iter_mut().zip(&o).for_each(|(a, b)| *a -= c * b); }
            let l = dot(&n[i], &n[i]).sqrt();
            n[i].iter_mut().for_each(|a| *a /= l);
        }
        q = n;
    }
    let part: Vec<String> = q.iter().map(|q| format!("{:.1}", 100. * m.iter().map(|r| dot(r, q).powi(2)).sum::<f32>() / total)).collect();
    println!("share of the slope's energy by direction, %: {}", part.join(" "));
    let mut o = BufWriter::new(std::fs::File::create(out).unwrap());
    for f in &fens { for j in at(f) { for q in &q { o.write_all(&dot(&j, q).to_le_bytes()).unwrap(); } } }
    drop(at);
    println!("{} positions; own value against the engine's, largest difference {worst} cp", fens.len());
}
'''
    open(d + "discover.rs", "w").write(s)
