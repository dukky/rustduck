
impl HeadNet {
    /// Study: the head's inner values (z1, z2, the pair products) and output.
    #[cfg(target_arch = "x86_64")]
    pub(crate) fn study(&self, b: usize, us: &[i16; H], them: &[i16; H]) -> ([f32; H1], [f32; H2], [u8; N_IN], f32) {
        SCRATCH.with(|s| {
            let s = unsafe { &mut *s.get() };
            let n = kernels::activate(us, &mut s.x.0[..HALF], 0, &mut s.nnz, 0);
            let n = kernels::activate(them, &mut s.x.0[HALF..], HALF / 4, &mut s.nnz, n);
            let zi = kernels::l1(self, b, &s.x, &s.nnz[..n]);
            let z1: [f32; H1] = std::array::from_fn(|k| zi[k] as f32 * (1.0 / Z1_DIV) + self.b1[b][k]);
            let mut z2 = self.b2[b];
            for k in 0..KA {
                let c = z1[k].clamp(0.0, 1.0);
                for m in 0..H2 {
                    z2[m] += self.w2[b][k][m] * (c * c);
                }
            }
            let out = self.l1_rest(b, &s.x, &mut s.nnz, n);
            (z1, z2, s.x.0, out)
        })
    }
}
