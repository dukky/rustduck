"""Patch a disposable 5eb6d942 source archive for the root ceiling replay."""

from pathlib import Path
import sys


def replace(name, before, after):
    path = Path(sys.argv[1]) / "src" / name
    source = path.read_text()
    if source.count(before) != 1:
        raise ValueError(f"unexpected source in {name}: {before}")
    path.write_text(source.replace(before, after))


replace("main.rs", "spawn(uci_main)", "spawn(ceiling::run)")
replace("main.rs", "mod datagen;", 'mod datagen;\n#[path = "../ceiling.rs"] mod ceiling;')
replace("rel/slow.rs", "let occ = b.occ_all();", """let Some(occ) = crate::ceiling::occupancy(b.occ_all()) else {
        return more;
    };""")
replace("evalcache.rs", "fn miss(&mut self, board: &Board, key: u64) -> i32 {",
        "fn miss(&mut self, board: &Board, key: u64) -> i32 {\n        crate::ceiling::observe(board);")
replace("nnue.rs", "let h = net.head.as_ref().expect(\"HEAD net without head\").forward(b, us, them);",
        """let head = net.head.as_ref().expect("HEAD net without head");
    if crate::ceiling::wants_features() {
        crate::ceiling::save_features(head.ceiling_features(b, us, them));
    }
    let h = head.forward(b, us, them);""")
replace("nnue.rs", "if m.valid.get() == 0 && net.small_out {",
        "if m.valid.get() == 0 && net.small_out && !crate::ceiling::wants_features() {")
replace("nnue_head.rs", "    /// `forward` on an input already in `s` (the fused update's output).",
        """    // Final hidden activations plus the skip, before the output weights.
    pub(crate) fn ceiling_features(&self, b: usize, us: &[i16; H], them: &[i16; H]) -> Vec<f32> {
        let mut x = Input::new([0; N_IN]);
        let mut nnz = [0u16; NNZ_BUF];
        let n = kernels::activate(us, &mut x.0[..HALF], 0, &mut nnz, 0);
        let n = kernels::activate(them, &mut x.0[HALF..], HALF / 4, &mut nnz, n);
        let z1 = kernels::l1(self, b, &x, &nnz[..n]);
        let mut z2 = self.b2[b];
        for k in 0..KA {
            let a = (z1[k] as f32 * (1.0 / Z1_DIV) + self.b1[b][k]).clamp(0.0, 1.0);
            for (v, w) in z2.iter_mut().zip(self.w2[b][k]) {
                *v += w * (a * a);
            }
        }
        let mut features = vec![1.0];
        features.extend(z2.map(|z| z.clamp(0.0, 1.0).powi(2)));
        features.push(z1[H1 - 1] as f32 * (1.0 / Z1_DIV) + self.b1[b][H1 - 1]);
        features
    }

    /// `forward` on an input already in `s` (the fused update's output).""")
