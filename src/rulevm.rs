//! Research only (branch rule-search-1228): small formulas set by UCI options and run
//! inside the search. A program is a list of tokens in reverse Polish order, separated
//! by commas: input names, integer constants and the operations below.
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering::Relaxed};

#[derive(Copy, Clone, Debug, PartialEq)]
enum Op {
    In(u8),
    C(i32),
    Add,
    Sub,
    Mul,
    Div,
    Min,
    Max,
    Gt,
    If,
    Neg,
    Abs,
}

pub(crate) struct Prog(Vec<Op>);

pub(crate) const NODE_IN: &[&str] = &["e", "d", "imp", "delta", "corr", "cut", "ttm", "ttpv", "ttd", "pc", "th", "ply"];
pub(crate) const MOVE_IN: &[&str] = &[
    "e", "d", "imp", "delta", "m", "hist", "cont", "cut", "pv", "ttpv", "ttm", "chk", "kil", "pc", "r", "qt",
];

pub(crate) static NODE: AtomicPtr<Prog> = AtomicPtr::new(std::ptr::null_mut());
pub(crate) static LMR: AtomicPtr<Prog> = AtomicPtr::new(std::ptr::null_mut());
pub(crate) static EXT: AtomicPtr<Prog> = AtomicPtr::new(std::ptr::null_mut());
pub(crate) static RFP_OFF: AtomicBool = AtomicBool::new(false);

const LIM: i64 = 1 << 24;

pub(crate) fn parse(text: &str, names: &[&str]) -> Option<Prog> {
    let mut ops = Vec::new();
    let mut h = 0i32;
    for t in text.split([',', ' ']).filter(|t| !t.is_empty()) {
        let (op, need, change) = match t {
            "+" => (Op::Add, 2, -1),
            "-" => (Op::Sub, 2, -1),
            "*" => (Op::Mul, 2, -1),
            "/" => (Op::Div, 2, -1),
            "min" => (Op::Min, 2, -1),
            "max" => (Op::Max, 2, -1),
            ">" => (Op::Gt, 2, -1),
            "if" => (Op::If, 3, -2),
            "neg" => (Op::Neg, 1, 0),
            "abs" => (Op::Abs, 1, 0),
            _ => match names.iter().position(|n| *n == t) {
                Some(i) => (Op::In(i as u8), 0, 1),
                None => (Op::C(t.parse().ok()?), 0, 1),
            },
        };
        if h < need {
            return None;
        }
        h += change;
        if h > 31 {
            return None;
        }
        ops.push(op);
    }
    (h == 1).then_some(Prog(ops))
}

/// Sets a slot; the old program is leaked (a handful of bytes, research only).
pub(crate) fn set(name: &str, value: &str) -> bool {
    let (slot, names) = match name {
        "rulenode" => (&NODE, NODE_IN),
        "rulelmr" => (&LMR, MOVE_IN),
        "ruleext" => (&EXT, MOVE_IN),
        "rfpoff" => {
            RFP_OFF.store(value.trim() == "1", Relaxed);
            return true;
        }
        _ => return false,
    };
    let p = match parse(value, names) {
        Some(p) => Box::into_raw(Box::new(p)),
        None => {
            if !matches!(value.trim(), "" | "none") {
                println!("info string bad rule {value}");
            }
            std::ptr::null_mut()
        }
    };
    slot.store(p, Relaxed);
    true
}

#[inline(always)]
pub(crate) fn get(slot: &AtomicPtr<Prog>) -> Option<&'static Prog> {
    // Programs are never freed.
    unsafe { slot.load(Relaxed).as_ref() }
}

impl Prog {
    #[inline(never)]
    pub(crate) fn run(&self, x: &[i32]) -> i32 {
        let mut s = [0i64; 32];
        let mut n = 0usize;
        for op in &self.0 {
            match *op {
                Op::In(i) => {
                    s[n] = x[i as usize] as i64;
                    n += 1;
                    continue;
                }
                Op::C(c) => {
                    s[n] = c as i64;
                    n += 1;
                    continue;
                }
                Op::Neg => {
                    s[n - 1] = -s[n - 1];
                    continue;
                }
                Op::Abs => {
                    s[n - 1] = s[n - 1].abs();
                    continue;
                }
                Op::If => {
                    s[n - 3] = if s[n - 3] > 0 { s[n - 2] } else { s[n - 1] };
                    n -= 2;
                    continue;
                }
                _ => {}
            }
            let (a, b) = (s[n - 2], s[n - 1]);
            n -= 1;
            s[n - 1] = match *op {
                Op::Add => a + b,
                Op::Sub => a - b,
                Op::Mul => a * b,
                Op::Div => {
                    if b == 0 {
                        0
                    } else {
                        a / b
                    }
                }
                Op::Min => a.min(b),
                Op::Max => a.max(b),
                _ => (a > b) as i64,
            }
            .clamp(-LIM, LIM);
        }
        s[0] as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn programs() {
        let r = |t: &str| parse(t, NODE_IN).map(|p| p.run(&[250, 3, 1, 0, 0, 0, 0, 0, 0, 20, 0, 5]));
        assert_eq!(r("e,d,80,*,-"), Some(10));
        assert_eq!(r("imp,e,d,if"), Some(250));
        assert_eq!(r("e,0,/"), Some(0));
        assert_eq!(r("d,e,min,neg"), Some(-3));
        assert_eq!(r("e,-"), None);
        assert_eq!(r("e,d"), None);
        assert_eq!(r("e,zz,+"), None);
    }
}
