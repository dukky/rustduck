use crate::{search, uci, Board as Position, EngineState};
use std::cell::RefCell;
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}
struct State {
    models: Vec<Net>,
    cache: Vec<Slot>,
    mode: usize,
    epoch: u64,
    calls: usize,
}
const CAP: usize = 2048;
impl State {
    fn new() -> Self {
        let mut seed = 19;
        let mut row = || {
            std::array::from_fn(|_| {
                seed = hash(seed);
                (seed as i32 as f32) * 1.0e-10
            })
        };
        let models = (0..3)
            .map(|_| Net {
                features: (0..3072).map(|_| row()).collect(),
                hidden: std::array::from_fn(|_| std::array::from_fn(|_| row())),
            })
            .collect();
        Self {
            models,
            cache: vec![
                Slot {
                    tag: 0,
                    v: [0.; 32]
                };
                CAP * 3
            ],
            mode: 0,
            epoch: 0,
            calls: 0,
        }
    }
    #[inline(never)]
    fn score<const PAIRS: bool, const LIGHT: bool, const CACHED: bool>(
        &mut self,
        b: &Board,
    ) -> f32 {
        let k = key(b, true);
        let mut y = [0f32; 32];
        for g in 0..3 {
            let mask = if PAIRS { 7 ^ (1 << g) } else { 1 << g };
            let tag = (if PAIRS {
                k.part[(g + 1) % 3] ^ k.part[(g + 2) % 3]
            } else {
                k.part[g]
            }) ^ k.mirror
                ^ self.epoch;
            let slot = &mut self.cache[g * CAP + (tag as usize & (CAP - 1))];
            let v = if LIGHT && g == 2 {
                evaluate(b, mask, &self.models[g], true)
            } else if !CACHED {
                evaluate(b, mask, &self.models[g], false)
            } else {
                if slot.tag != tag {
                    slot.v = evaluate(b, mask, &self.models[g], false);
                    slot.tag = tag;
                }
                slot.v
            };
            for j in 0..32 {
                y[j] += v[j];
            }
        }
        let mut s = 0.;
        for i in 0..16 {
            s += (y[i] - 0.5) * (y[i + 16] - 0.5);
        }
        s
    }
}
pub fn probe(board: &Position) {
    STATE.with_borrow_mut(|state| {
        let st = state.as_mut().unwrap();
        st.calls += 1;
        let b = &board.bb.pieces;
        let b = b.as_flattened().try_into().unwrap();
        std::hint::black_box(match st.mode {
            0 => 0.,
            1 => st.score::<false, false, true>(b),
            2 => st.score::<false, true, true>(b),
            3 => st.score::<true, false, true>(b),
            4 => st.score::<false, false, false>(b),
            _ => std::hint::black_box(0.),
        });
    });
}
pub fn run() {
    let mut e = crate::hugebox::HugeBox::new(EngineState::new());
    e.set_hash(16);
    let rows = std::io::stdin()
        .lines()
        .map(|s| s.unwrap().split_once('|').unwrap().1.to_string())
        .collect::<Vec<_>>();
    let mut b = Position::new();
    STATE.set(Some(State::new()));
    let mut refmoves = None;
    for pass in 0..8 {
        let mut stats = [0.; 6];
        for j in 0..6 {
            let mode = if pass % 2 == 0 {
                (j + pass / 2) % 6
            } else {
                (5 - j + pass / 2) % 6
            };
            let mut moves = vec![];
            let mut calls = 0;
            for (i, row) in rows.iter().enumerate() {
                e.clear_for_new_game();
                uci::handle_position(&format!("position {row}"), &mut b, &mut e);
                STATE.with_borrow_mut(|s| {
                    let st = s.as_mut().unwrap();
                    st.mode = mode;
                    st.calls = 0;
                    st.epoch = hash((pass * 10000 + j * 100 + i + 1) as u64);
                });
                let t = std::time::Instant::now();
                moves.push(search::handle_go("go nodes 25000", &mut b, &mut e));
                stats[mode] += t.elapsed().as_secs_f64();
                calls += STATE.with_borrow(|s| s.as_ref().unwrap().calls);
            }
            if let Some(reference) = &refmoves {
                assert_eq!(&(moves, calls), reference);
            } else {
                refmoves = Some((moves, calls));
            }
            assert_eq!(calls, 863580);
        }
        eprintln!("{} {:?}", pass, stats);
    }
}
