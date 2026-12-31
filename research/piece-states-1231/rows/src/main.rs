//! rows FILE: for each 32-byte record the relation rows of both perspectives as the trainer of branch xray-inputs-1230 numbers them, sorted; then its target and
//! output bucket. check.py compares them with feed's. `../trainer` is a link to that trainer, made by check.sh.
use nnue_trainer::{decode, rel, KingLayout, Rec};
fn main() {
    rel::set(2, 512);
    let kl = &KingLayout { name: "one", buckets: [0; 64], mirror: true, experts: 1, per_side: false, route: None, queen_route: None };
    let mut out = rel::Rels::NONE;
    for r in std::fs::read(std::env::args().nth(1).unwrap()).unwrap().chunks_exact(32) {
        let r: Rec = r.try_into().unwrap();
        let s = decode(&r, 0.5, 8, false, kl);
        rel::fill(&s, &mut out);
        let t = [0, 1].map(|p| { let mut v = out.f[p][..out.n].to_vec(); v.sort(); v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") });
        println!("{};{};{:.6};{}", t[0], t[1], s.target, s.bucket);
    }
}
