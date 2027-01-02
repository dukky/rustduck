//! `evals --net N --data F --out O --threads T`: the net's output (f32, side to move, in units of eval / 400) for every record of F.
//! `visits --counts FILE --seed S --read R --stride K --chunks src:chunk,...`: how often the streaming loader had
//! visited each chunk when R positions were read (docs/full-net-2027-01-02.md). FILE: one chunk count per source, in `--data` order.

use crate::stream::open_sources;
use crate::{decode, forward, load_net, KingLayout, Rec, Rng};
use std::path::PathBuf;

pub fn cmd_evals(args: &[String]) {
    let (mut net, mut data, mut out, mut kl, mut threads) = (None, None, None, KingLayout::by_name("kb64-a"), 4usize);
    for a in args.chunks_exact(2) {
        match a[0].as_str() {
            "--net" => net = Some(PathBuf::from(&a[1])),
            "--data" => data = Some(PathBuf::from(&a[1])),
            "--out" => out = Some(PathBuf::from(&a[1])),
            "--king-buckets" => kl = KingLayout::by_name(&a[1]),
            "--threads" => threads = a[1].parse().unwrap(),
            o => panic!("unknown option {o}"),
        }
    }
    let (p, sh) = load_net(&net.unwrap(), 8, kl.kb());
    let mut recs: Vec<Rec> = Vec::new();
    for s in open_sources(&[data.unwrap()]) {
        for c in 0..s.chunks() {
            s.read_chunk(c, &mut recs).unwrap();
        }
    }
    let mut v = vec![0f32; recs.len()];
    let n = recs.len().div_ceil(threads);
    std::thread::scope(|sc| {
        for (r, v) in recs.chunks(n).zip(v.chunks_mut(n)) {
            let p = &p;
            sc.spawn(move || {
                let mut acc = vec![0f32; 2 * sh.h];
                for (r, v) in r.iter().zip(v) {
                    *v = forward(p, sh, &decode(r, 0.5, sh.buckets, false, kl), &mut acc);
                }
            });
        }
    });
    let out = out.unwrap();
    std::fs::write(&out, v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    std::fs::write(out.with_extension("rec"), recs.concat()).unwrap();
    println!("{} positions H={}", recs.len(), sh.h);
}

pub fn cmd_visits(args: &[String]) {
    let (mut counts, mut seed, mut read, mut want) = (Vec::<u32>::new(), 0u64, 0f64, Vec::<(u32, u32)>::new());
    for a in args.chunks_exact(2) {
        match a[0].as_str() {
            "--counts" => counts = std::fs::read_to_string(&a[1]).unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect(),
            "--seed" => seed = a[1].parse().unwrap(),
            "--read" => read = a[1].parse().unwrap(),
            "--chunks" => want = a[1].split(',').map(|x| x.split_once(':').unwrap()).map(|(s, c)| (s.parse().unwrap(), c.parse().unwrap())).collect(),
            o => panic!("unknown option {o}"),
        }
    }
    // As `pass_order` with every weight 1; `read` in passes (chunks are equally large but for a file's last).
    let s = seed ^ 0xF00D;
    let mut n = vec![0u32; want.len()];
    for pass in 0..read.ceil() as u64 {
        let mut v: Vec<(u32, u32)> = counts.iter().enumerate().flat_map(|(s, &k)| (0..k).map(move |c| (s as u32, c))).collect();
        if read >= (pass + 1) as f64 {
            n.iter_mut().for_each(|x| *x += 1);
            continue;
        }
        crate::shuffle(&mut v, &mut Rng::new(s ^ pass.wrapping_mul(0xD6E8_FEB8_6659_FD93)));
        let end = ((read - pass as f64) * v.len() as f64) as usize;
        let first: std::collections::HashSet<_> = v[..end].iter().collect();
        n.iter_mut().zip(&want).for_each(|(x, w)| *x += first.contains(w) as u32);
    }
    println!("{}", n.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "));
}
