// One learned-sized code vector per piece-square. Two register shuffles
// per piece compose cached functions before pooling. Timing weights only.
use std::arch::aarch64::*;
impl State {
    #[inline(never)]
    fn lookup<const DEPTH: usize>(&mut self, b: &Board) -> f32 {
        let p = hash(b[0]) ^ hash(b[6]).rotate_left(13);
        let m = hash(b[1]).rotate_left(1)
            ^ hash(b[7]).rotate_left(17)
            ^ hash(b[2]).rotate_left(31)
            ^ hash(b[8]).rotate_left(47);
        let mut tables = [[0u8; 16]; 4];
        for g in 0..if DEPTH == 1 { 1 } else { 2 } {
            let tag = (if g == 0 { p } else { m }) ^ self.epoch;
            let slot = &mut self.cache[g * CAP + (tag as usize & (CAP - 1))];
            if slot.tag != tag {
                let net = &self.models[g];
                let mut v = evaluate(b, 1 << g, net, false);
                if DEPTH == 4 {
                    v = dots(&dots(&v, &net.hidden[0]), &net.hidden[1]);
                }
                for j in 0..16 {
                    let x = (v[j] * 293.0) as u32;
                    slot.v[j] = f32::from_bits((x & 15) | (((x >> 4) & 15) << 8));
                }
                slot.tag = tag;
            }
            for j in 0..16 {
                let x = slot.v[j].to_bits();
                tables[g][j] = x as u8;
                tables[g + 2][j] = (x >> 8) as u8;
            }
        }
        unsafe {
            let t = tables.as_ptr().cast::<u8>();
            let a = vld1q_u8(t);
            let c = vld1q_u8(t.add(16));
            let d = vld1q_u8(t.add(32));
            let f = vld1q_u8(t.add(48));
            let mut y = vdupq_n_u8(0);
            let mut z = vdupq_n_u8(0);
            for i in [1, 2, 3, 4, 5, 7, 8, 9, 10, 11] {
                let mut bb = b[i];
                while bb != 0 {
                    let k = i * 64 + bb.trailing_zeros() as usize;
                    bb &= bb - 1;
                    let q = self.codes[k].as_ptr();
                    let x = vqtbl1q_u8(a, vld1q_u8(q));
                    y = vaddq_u8(y, if DEPTH == 1 { x } else { vqtbl1q_u8(c, x) });
                    if DEPTH >= 3 {
                        z = vaddq_u8(z, vqtbl1q_u8(d, vqtbl1q_u8(f, vld1q_u8(q.add(16)))));
                    }
                }
            }
            // Trace only, at most 16 nonpawns. Promotions need widening.
            (vaddlvq_u8(y) + vaddlvq_u8(z)) as f32
        }
    }
}
