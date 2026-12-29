import re
p='src/rel.rs'; s=open(p).read()
s=s.replace("#[cfg(test)]\n/// Both perspectives' sums","#[allow(dead_code)]\n/// Both perspectives' sums"); open(p,'w').write(s)
p='src/nnue.rs'; s=open(p).read()
a="        self.evaluate_with(stm, pieces, Some(rel.sums(self.top)))\n"
assert a in s
s=s.replace(a,"""        let (got, want) = (rel.sums(self.top), crate::rel::from_scratch(rows, board));
        assert!(board.bb.pieces[0][5] == 0 || board.bb.pieces[1][5] == 0 || (board.bb.pieces[0][0] | board.bb.pieces[1][0]) & 0xff000000000000ff != 0 || (0..2).all(|p| got[p].0 == want[p].0), "REL MISMATCH {}", crate::tune::board_to_fen(board));
        let e = self.evaluate_with(stm, pieces, Some(got));
        let mut acc = Accumulator::refresh_with::<L>(&self.net, board);
        { use std::sync::atomic::*; static M: AtomicI32 = AtomicI32::new(0);
          let mut only = Accumulator { v: [[0; H]; 2] }; only.v = [0, 1].map(|p| want[p].plus(&only.v[p]));
          let m = (0..2).flat_map(|p| (0..H).map(move |i| (p, i))).map(|(p, i)| (acc.v[p][i] as i32 + only.v[p][i] as i32).abs()).max().unwrap();
          if M.fetch_max(m, Ordering::Relaxed) < m { eprintln!("LANE {m} {}", crate::tune::board_to_fen(board)); } }
        acc.v = [0, 1].map(|p| want[p].plus(&acc.v[p]));
        assert!(board.bb.pieces[0][5] == 0 || board.bb.pieces[1][5] == 0 || (board.bb.pieces[0][0] | board.bb.pieces[1][0]) & 0xff000000000000ff != 0 || e == evaluate_acc(&self.net, &acc, stm, pieces), "EVAL MISMATCH {}", crate::tune::board_to_fen(board));
        e
"""); open(p,'w').write(s)
