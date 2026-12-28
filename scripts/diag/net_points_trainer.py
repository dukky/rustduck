#!/usr/bin/env python3
"""Lets a copy of the CPU trainer say which rows it switches on: `fen-eval` then ends each line with "| rows | rows", the
side to move's first, relation rows with an r, sorted, as scripts/netref.py trainer reads them. usage: net_points_trainer.py LIB_RS
"""
import sys

OLD = '        println!("{line} | {:.4}", forward(&p, sh, &s, &mut acc) * SCALE);\n'
NEW = '''        let mut rel = rel::Rels::NONE;
        rel::fill(&s, &mut rel);
        let rows = [0, 1].map(|i| {
            let (mut f, mut r) = (s.f[i][..s.n].to_vec(), rel.f[i][..rel.n].to_vec());
            f.sort_unstable();
            r.sort_unstable();
            f.iter().map(|x| x.to_string()).chain(r.iter().map(|x| format!("r{x}"))).collect::<Vec<_>>().join(" ")
        });
        println!("{line} | {:.7} | {} | {}", forward(&p, sh, &s, &mut acc) * SCALE, rows[0], rows[1]);
'''
text = open(sys.argv[1]).read()
assert text.count(OLD) == 1, "fen-eval has changed"
open(sys.argv[1], "w").write(text.replace(OLD, NEW))
