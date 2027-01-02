impl HeadNet {
    pub(super) fn expose(&self, b: usize, us: &[i16; H], them: &[i16; H]) -> ([f32; H1], f32) {
        let mut x = Input::new([0; N_IN]);
        let mut nnz = [0u16; NNZ_BUF];
        let n = scalar::activate(us, &mut x.0[..HALF], 0, &mut nnz, 0);
        let n = scalar::activate(them, &mut x.0[HALF..], HALF / 4, &mut nnz, n);
        let sums = scalar::l1(self, b, &x, &nnz[..n]);
        (
            std::array::from_fn(|k| sums[k] as f32 * (1. / Z1_DIV) + self.b1[b][k]),
            self.forward(b, us, them),
        )
    }
}
