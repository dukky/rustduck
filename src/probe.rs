//! Measuring only (`--features probe`): counters for conditions and values in the
//! search, printed by the `probedump` command. Without the feature the macros
//! expand to nothing, so play and speed are unchanged.
#[cfg(feature = "probe")]
mod imp {
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    static CNT: Mutex<BTreeMap<String, (u64, u64)>> = Mutex::new(BTreeMap::new());
    static VAL: Mutex<BTreeMap<String, BTreeMap<i32, u64>>> = Mutex::new(BTreeMap::new());
    pub(crate) fn hit(name: &str, c: bool) {
        let mut m = CNT.lock().unwrap();
        if !m.contains_key(name) {
            m.insert(name.to_string(), (0, 0));
        }
        let e = m.get_mut(name).unwrap();
        e.0 += 1;
        e.1 += c as u64;
    }
    pub(crate) fn val(name: &str, v: i32) {
        let mut m = VAL.lock().unwrap();
        if !m.contains_key(name) {
            m.insert(name.to_string(), BTreeMap::new());
        }
        *m.get_mut(name).unwrap().entry(v).or_default() += 1;
    }
    pub(crate) fn dump() {
        for (n, (a, b)) in CNT.lock().unwrap().iter() {
            println!("cnt {n:<44} {a:>10} {b:>10} {:>8.3}%", 100.0 * *b as f64 / (*a).max(1) as f64);
        }
        for (n, h) in VAL.lock().unwrap().iter() {
            let t: u64 = h.values().sum();
            let q = |p: f64| {
                let (mut s, want) = (0, (p * t as f64) as u64);
                for (v, c) in h {
                    s += c;
                    if s > want {
                        return *v;
                    }
                }
                *h.keys().last().unwrap()
            };
            println!(
                "val {n:<34} n={t} min={} p1={} p5={} p25={} p50={} p75={} p95={} p99={} max={}",
                h.keys().next().unwrap(), q(0.01), q(0.05), q(0.25), q(0.5), q(0.75), q(0.95), q(0.99), h.keys().last().unwrap()
            );
        }
        println!("probeok");
        CNT.lock().unwrap().clear();
        VAL.lock().unwrap().clear();
    }
}
#[cfg(feature = "probe")]
pub(crate) use imp::*;

#[cfg(feature = "probe")]
macro_rules! cnt { ($n:expr, $c:expr) => { crate::probe::hit(&$n, $c) }; }
#[cfg(not(feature = "probe"))]
macro_rules! cnt { ($n:expr, $c:expr) => {}; }
#[cfg(feature = "probe")]
macro_rules! val { ($n:expr, $c:expr) => { crate::probe::val(&$n, $c) }; }
#[cfg(not(feature = "probe"))]
macro_rules! val { ($n:expr, $c:expr) => {}; }
/// Statements compiled only into the measuring build.
#[cfg(feature = "probe")]
macro_rules! probe { ($($t:tt)*) => { $($t)* }; }
#[cfg(not(feature = "probe"))]
macro_rules! probe { ($($t:tt)*) => {}; }
pub(crate) use {cnt, probe, val};
