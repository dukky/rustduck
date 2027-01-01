# applies the trace to src/rel/xray.rs (temporary, counts only)
p='src/rel/xray.rs'; s=open(p).read()
s=s.replace("""    // SAFETY: there is room in the lists, as asserted.
    unsafe {
        gone.each(""","""    let (g0, n0) = (*l_gone, *l_n);
    let m_look = ((olds | news) & (at | !untouched)).count_ones();
    let att_touched = (0..64).fold(0u64, |m, s| m | ((old.att[s] & at != 0) as u64) << s) | at;
    let m_att = ((olds | news) & att_touched).count_ones();
    // SAFETY: there is room in the lists, as asserted.
    unsafe {
        gone.each(""",1)
s=s.replace("""            *l_n += 1;
        });
    }
}
""","""            *l_n += 1;
        });
        trace(&[0xFFFF_FFF0, at.count_ones(), news.count_ones(), m_look, m_att, (*l_gone - g0) as u32, (*l_n - n0) as u32]);
        for p in 0..2 {
            let r = |i: usize| (*row[p].add(i) - first) / WIDTH as u32;
            let g: Vec<u32> = (g0..*l_gone).map(r).collect();
            let c: Vec<u32> = (*l_n - (*l_n - n0 - (*l_gone - g0))..*l_n).map(r).collect();
            trace(&g);
            trace(&c);
        }
    }
}

fn trace(x: &[u32]) {
    use std::io::Write;
    static F: std::sync::Mutex<Option<std::io::BufWriter<std::fs::File>>> = std::sync::Mutex::new(None);
    let mut f = F.lock().unwrap();
    let f = f.get_or_insert_with(|| std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(std::env::var("XTRACE").unwrap()).unwrap()));
    for v in x {
        f.write_all(&v.to_le_bytes()).unwrap();
    }
}
""",1)
assert s.count('trace(&g)')==1 and 'm_look' in s
open(p,'w').write(s)
