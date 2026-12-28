import sys
r=sys.argv[1]; p=r+'/src/main.rs'; t=open(p).read(); a='        if cmd.starts_with("extract ") {'; assert t.count(a)==1
t=t.replace(a,'''        if cmd.starts_with("lseval ") {
            use std::io::Write;
            let a: Vec<&str> = cmd.split_whitespace().collect();
            let mut o = std::io::BufWriter::new(std::fs::File::create(a[2]).unwrap());
            let mut b = Board::new();
            let ev = |b: &mut Board| { b.attach_nnue(engine.active_net()); b.nnue.as_deref().unwrap().evaluate(b.side_to_move, b.squares.iter().filter(|x| x.is_some()).count() as u32) };
            for l in std::fs::read_to_string(a[1]).unwrap().lines() {
                let mut p = l.split('|').skip(1);
                b.set_fen(p.next().unwrap());
                let e = ev(&mut b);
                let c = p.next().map_or(0, |m| { let m = movegen::parse_uci_move(&mut b, m.trim()).unwrap(); b.make_move(m); -ev(&mut b) });
                let _ = writeln!(o, "{e} {c}");
            }
            let _ = o.flush();
            println!("lseval done");
            continue;
        }
'''+a); open(p,'w').write(t)
