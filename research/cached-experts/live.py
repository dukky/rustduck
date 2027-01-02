"""Build the live null test with the same arithmetic as the standalone replay."""
from pathlib import Path
import sys
here = Path(__file__).parent
src = Path('tmp/parts/live/src')
width = int(sys.argv[1])
assert width in [16,32]
common = (here/'reuse.rs').read_text().split('fn read()')[0]
layers = (here/'timing.rs').read_text().split('type V =')[1].split('fn replay')[0]
code = common+'type V ='+layers.replace('net: &Net)', 'net: &Net, light: bool)').replace('    dots(&dots', '    if light { return x; }\n    dots(&dots') + (here/'live.rs').read_text()
for pattern in ['; 32]', '0..32 {']:
    code=code.replace(pattern,pattern.replace('32',str(width)))
code=code.replace('for i in 0..16 {\n            s +=',f'for i in 0..{width//2} {{\n            s +=').replace('i + 16]',f'i + {width//2}]')
if len(sys.argv)>2:
    assert width == 16
    code = code[:code.index("    let right",code.index("fn evaluate"))] + "    let m=0;\n" + code[code.index("    for i in 0..12",code.index("fn evaluate")):]
    code = code[:code.index("            1 => st.score")] + """            1 => st.stable::<false,false>(b),
            2 => st.stable::<false,true>(b),
            3 => st.stable::<true,false>(b),
            4 => st.stable::<true,true>(b),
""" + code[code.index("            _ => std::hint"):]
    code += (here/'stable.rs').read_text()
(src/'experts.rs').write_text(code)
for name, old, new in [('main.rs','spawn(uci_main)','spawn(experts::run)'),('main.rs','mod datagen;', 'mod datagen;\nmod experts;'),('evalcache.rs','fn miss(&mut self, board: &Board, key: u64) -> i32 {','fn miss(&mut self, board: &Board, key: u64) -> i32 {\n        crate::experts::probe(board);')]:
    p=src/name
    text=p.read_text()
    assert text.count(old)==1
    p.write_text(text.replace(old,new))
