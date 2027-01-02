from pathlib import Path
import sys
here=Path(__file__).parent
src=Path('tmp/parts/live/src/experts.rs')
p=src.read_text().split('// One fixed board orientation.')[0]
p=p.replace('struct State {','struct State {\n    codes: Vec<[u8;32]>,').replace('            models,','''            codes:(0..768).map(|k|std::array::from_fn(|i| (hash(32*k+i as u64)&15) as u8)).collect(),
            models,''')
for k,name in enumerate(('false,false','false,true','true,false','true,true'),1):
    old='st.stable::<'+name+'>'
    assert p.count(old)==1
    p=p.replace(old,'st.lookup::<'+str(k)+'>')
src.write_text(p+(here/'lookup.rs').read_text())
