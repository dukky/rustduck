// One fixed board orientation. The output would condition the ordinary head.
impl State {
    #[inline(never)]
    fn stable<const JOINT: bool, const EXTRA: bool>(&mut self, b: &Board) -> f32 {
        let p = hash(b[0]) ^ hash(b[6]).rotate_left(13);
        let m = hash(b[1]).rotate_left(1)
            ^ hash(b[7]).rotate_left(17)
            ^ hash(b[2]).rotate_left(31)
            ^ hash(b[8]).rotate_left(47);
        let mut y = [0f32; 16];
        for g in 0..if JOINT { 1 } else { 2 } {
            let mask = if JOINT { 3 } else { 1 << g };
            let tag = (if JOINT {
                p ^ m
            } else if g == 0 {
                p
            } else {
                m
            }) ^ self.epoch;
            let slot = &mut self.cache[g * CAP + (tag as usize & (CAP - 1))];
            if slot.tag != tag {
                let net = &self.models[g];
                let mut v = evaluate(b, mask, net, false);
                if EXTRA {
                    v = dots(&dots(&v, &net.hidden[0]), &net.hidden[1]);
                }
                slot.v = v;
                slot.tag = tag;
            }
            for i in 0..16 {
                y[i] += slot.v[i];
            }
        }
        let mut s = 0.;
        for j in 0..8 {
            s += (y[j] - 0.5) * (y[j + 8] - 0.5);
        }
        s
    }
}
