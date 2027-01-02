"""Add a static learned table between the two context tables."""
from pathlib import Path
p=Path('tmp/parts/live/src/experts.rs')
s=p.read_text()
a=s.index('                    let x = vqtbl1q')
b=s.index('                }\n            }\n            // <=16',a)
s=s[:a]+'''                    let first = vld1q_u8(q);
                    let second = vld1q_u8(q.add(16));
                    let x = vqtbl1q_u8(a,first);
                    let w = if DEPTH==1 {x} else {vqtbl1q_u8(second,x)};
                    y = vaddq_u8(y, if DEPTH<=2 {w} else {vqtbl1q_u8(c,w)});
                    if DEPTH==4 {
                        z=vaddq_u8(z,vqtbl1q_u8(d,vqtbl1q_u8(first,vqtbl1q_u8(f,second))));
                    }
'''+s[b:]
s=s.replace("0..if DEPTH == 1","0..if DEPTH <= 2")
s=s.replace("// Trace only, at most 16 nonpawns. Promotions need widening.","// Promotions can exceed 16 non-pawns. Sum in u16.")
s=s.replace("let mut y = vdupq_n_u8(0);","let mut y = vdupq_n_u16(0);").replace("let mut z = vdupq_n_u8(0);","let mut z = vdupq_n_u16(0);")
s=s.replace('vaddq_u8(y,','vpadalq_u8(y,').replace('vaddq_u8(z,','vpadalq_u8(z,').replace('vaddlvq_u8','vaddvq_u16')
p.write_text(s)
