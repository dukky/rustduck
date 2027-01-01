//! Labels from a teacher net: `--teacher-scores DIR --teacher-mix W,K[,PART]...`.
//!
//! The score half of a position's target, `sigmoid(score / 400)`, becomes `(1-W) sigmoid(score / 400) + W sigmoid(K t / 400)`,
//! `t` = the teacher's score. A source takes the first mix whose PART occurs in its path (no PART: every path); a source
//! without a mix keeps its labels. `--lambda` still weighs the result, and `--wdl-skip`, the shuffle and the order do not change
//! (the blend travels in two padding bytes, see `ahead.rs`).
//!
//! `teacher-score --data F --out DIR --threads N --cmd "PROGRAM ARGS"` makes the scores, one file `DIR/<name of F>.scores` a
//! source: `MAGIC`, positions u64, size of F u64, then one little-endian i16 a position in F's order, White's view, in label
//! units. F is only ever opened for reading. PROGRAM is asked on its stdin (u32 n, n records of 32 bytes) and answers n i16.

use crate::ahead;
use crate::packed::read_at;
use crate::stream::{open_sources, ChunkSource};
use crate::{sigmoid, Rec, REC, SCALE};
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"RDTEACH1";
const HEADER: u64 = 24;

fn header(positions: u64, source_len: u64) -> Vec<u8> {
    [&MAGIC[..], &positions.to_le_bytes(), &source_len.to_le_bytes()].concat()
}

fn scores_path(dir: &Path, source: &str) -> PathBuf {
    dir.join(format!("{}.scores", Path::new(source).file_name().unwrap().to_str().unwrap()))
}

/// Where each chunk's first position is in the file.
fn starts(s: &dyn ChunkSource) -> Vec<u64> {
    (0..s.chunks())
        .scan(0, |at, i| {
            let a = *at;
            *at += s.chunk_len(i);
            Some(a)
        })
        .collect()
}

#[derive(Default)]
pub struct Teacher {
    pub dir: Option<PathBuf>,
    mixes: Vec<(f32, f32, String)>,
}

impl Teacher {
    pub fn mix(&mut self, v: &str) {
        let f: Vec<&str> = v.splitn(3, ',').collect();
        let (w, k) = (f[0].parse().unwrap(), f[1].parse().unwrap());
        assert!((0.0..=1.0).contains(&w) && k > 0.0, "--teacher-mix W,K[,PART]: W in [0, 1], K > 0");
        self.mixes.push((w, k, f.get(2).unwrap_or(&"").to_string()));
    }

    /// The same sources with blended labels where a mix applies.
    pub fn wrap(&self, sources: Vec<Arc<dyn ChunkSource>>) -> Vec<Arc<dyn ChunkSource>> {
        let Some(dir) = &self.dir else {
            assert!(self.mixes.is_empty(), "--teacher-mix needs --teacher-scores");
            return sources;
        };
        let all: u64 = sources.iter().map(|s| s.positions()).sum();
        let mut done = vec![0u64; self.mixes.len()];
        let out = sources
            .into_iter()
            .map(|s| -> Arc<dyn ChunkSource> {
                let Some(m) = self.mixes.iter().position(|m| s.name().contains(&m.2)) else { return s };
                let (w, k, _) = self.mixes[m];
                if w == 0.0 {
                    return s;
                }
                let path = scores_path(dir, &s.name());
                let file = File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                let mut h = vec![0u8; HEADER as usize];
                file.read_exact_at(&mut h, 0).unwrap();
                let len = std::fs::metadata(s.name()).unwrap().len();
                let whole = file.metadata().unwrap().len() == HEADER + 2 * s.positions();
                assert!(h == header(s.positions(), len) && whole, "{} does not belong to {}", path.display(), s.name());
                done[m] += s.positions();
                Arc::new(Source { starts: starts(&*s), inner: s, file, w, k })
            })
            .collect();
        for ((w, k, part), n) in self.mixes.iter().zip(done) {
            println!("teacher: weight {w} scale {k} for {:.1}% of {all} positions ({part:?})", 100.0 * n as f64 / all as f64);
        }
        out
    }
}

struct Source {
    inner: Arc<dyn ChunkSource>,
    starts: Vec<u64>,
    file: File,
    w: f32,
    k: f32,
}

/// Blends the teacher's scores `t` into the records' labels.
fn relabel(recs: &mut [Rec], t: &[u8], w: f32, k: f32) {
    for (r, t) in recs.iter_mut().zip(t.chunks_exact(2)) {
        let own = sigmoid(i16::from_le_bytes([r[24], r[25]]) as f32 / SCALE);
        let new = sigmoid(k * i16::from_le_bytes([t[0], t[1]]) as f32 / SCALE);
        ahead::set_target(r, (1.0 - w) * own + w * new);
    }
}

impl ChunkSource for Source {
    fn name(&self) -> String {
        self.inner.name()
    }
    fn chunks(&self) -> usize {
        self.inner.chunks()
    }
    fn chunk_len(&self, i: usize) -> u64 {
        self.inner.chunk_len(i)
    }
    fn read_chunk(&self, i: usize, out: &mut Vec<Rec>) -> Result<(), String> {
        let n = out.len();
        self.inner.read_chunk(i, out)?;
        let mut t = vec![0u8; 2 * (out.len() - n)];
        read_at(&self.file, &mut t, HEADER + 2 * self.starts[i]).map_err(|e| format!("scores of {}: {e}", self.name()))?;
        relabel(&mut out[n..], &t, self.w, self.k);
        Ok(())
    }
    fn positions(&self) -> u64 {
        self.inner.positions()
    }
}

pub fn cmd_teacher_score(args: &[String]) {
    let (mut data, mut out, mut threads, mut cmd, mut chunks) = (Vec::new(), PathBuf::new(), 1usize, String::new(), usize::MAX);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let v = it.next().unwrap_or_else(|| panic!("missing value for {a}")).clone();
        match a.as_str() {
            "--data" => data.push(PathBuf::from(v)),
            "--out" => out = PathBuf::from(v),
            "--threads" => threads = v.parse().unwrap(),
            "--cmd" => cmd = v,
            "--max-chunks" => chunks = v.parse().unwrap(), // speed test: the rest stays 0 and the file unfinished
            other => panic!("unknown option {other}"),
        }
    }
    let (all, t0) = (AtomicU64::new(0), std::time::Instant::now());
    for s in open_sources(&data) {
        let path = scores_path(&out, &s.name());
        if path.exists() {
            println!("{} exists, skipped", path.display());
            continue;
        }
        let part = path.with_extension("part");
        let file = File::create(&part).unwrap();
        let starts = starts(&*s);
        let (next, last) = (AtomicUsize::new(0), s.chunks().min(chunks));
        std::thread::scope(|sc| {
            for _ in 0..threads.min(last) {
                sc.spawn(|| {
                    // A shell-free command line, one process a thread.
                    let words: Vec<&str> = cmd.splitn(2, ' ').collect();
                    let mut p = Command::new(words[0]).args(&words[1..]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
                    let (mut ask, mut answer) = (p.stdin.take().unwrap(), p.stdout.take().unwrap());
                    let mut recs: Vec<Rec> = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Relaxed);
                        if i >= last {
                            break;
                        }
                        recs.clear();
                        s.read_chunk(i, &mut recs).unwrap_or_else(|e| panic!("{e}"));
                        let mut q = Vec::with_capacity(4 + recs.len() * REC);
                        q.extend((recs.len() as u32).to_le_bytes());
                        recs.iter().for_each(|r| q.extend(r));
                        ask.write_all(&q).unwrap();
                        ask.flush().unwrap();
                        let mut a = vec![0u8; 2 * recs.len()];
                        answer.read_exact(&mut a).unwrap();
                        file.write_all_at(&a, HEADER + 2 * starts[i]).unwrap();
                        all.fetch_add(recs.len() as u64, Relaxed);
                    }
                    drop(ask);
                    p.wait().unwrap();
                });
            }
        });
        let len = std::fs::metadata(s.name()).unwrap().len();
        file.write_all_at(&header(s.positions(), len), 0).unwrap();
        file.sync_all().unwrap();
        let n = all.load(Relaxed);
        println!("{}: {} positions in all, {:.2}M/s", s.name(), n, n as f64 / t0.elapsed().as_secs_f64() / 1e6);
        if last == s.chunks() {
            std::fs::rename(&part, &path).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode, encode, NO_BUCKETS};

    #[test]
    fn blends_in_probabilities_from_the_side_to_move() {
        let fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1 | 80 | 1.0";
        let mut v = [encode(fen).unwrap()];
        relabel(&mut v, &(-40i16).to_le_bytes(), 0.25, 2.0);
        let p = 0.75 * sigmoid(0.2) + 0.25 * sigmoid(-0.2);
        let got = |l| decode(&v[0], l, 8, false, NO_BUCKETS).target;
        assert!((got(0.0) - (1.0 - p)).abs() < 2e-5 && (got(0.5) - 0.5 * (1.0 - p)).abs() < 2e-5);
    }

    #[test]
    fn scores_are_written_and_read_by_position() {
        let dir = std::env::temp_dir().join(format!("teacher-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // 70,000 records, two chunks; `cat`-like teacher: answers are not needed, the file is written here.
        let recs: Vec<Rec> = (0..70_000i32).map(|i| encode(&format!("8/8/4k3/8/8/4K3/{}/8 w - - 0 1 | {} | 0.5", ["4P3", "3P4"][i as usize % 2], i % 999)).unwrap()).collect();
        let src = dir.join("a.bin");
        std::fs::write(&src, recs.concat()).unwrap();
        let mut f = header(70_000, 70_000 * 32);
        (0..70_000i32).for_each(|i| f.extend(((i % 777) as i16).to_le_bytes()));
        std::fs::write(dir.join("a.bin.scores"), f).unwrap();
        let mut t = Teacher { dir: Some(dir.clone()), ..Default::default() };
        t.mix("1,1,a.bin");
        let s = t.wrap(open_sources(&[src]));
        let mut out = Vec::new();
        (0..s[0].chunks()).for_each(|c| s[0].read_chunk(c, &mut out).unwrap());
        for (i, r) in out.iter().enumerate() {
            assert!((ahead::target(r).unwrap() - sigmoid((i % 777) as f32 / SCALE)).abs() < 2e-5);
            assert_eq!(r[..28], recs[i][..28]);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
