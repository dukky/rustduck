#!/usr/bin/env python3
"""Timing of builds against each other on an Apple-silicon runner (branch shared-rules-1227 only, not for main). Reads docs/mac-timing.txt: lines
"SECONDS A B", A and B a commit or COMMIT+VARIANT (below). Every program is built in a folder of its own, must have a checksum of its own and bench 146525."""
import hashlib, os, re, shutil, subprocess, sys
WHOLE = "        self.undo[self.ply] = Made { undo, mv: Some(mv), key: self.key };\n"
DOWN = "    #[inline(always)]\n    fn down(&mut self"
KEEP = """    #[inline(always)]
    fn keep(&mut self, undo: Undo, mv: Move) {
        let to = &mut self.undo[self.ply];
        macro_rules! copy { ($($f:ident),*) => { $( to.undo.$f = unsafe { (&raw const undo.$f).read_volatile() }; )* } }
        copy!(captured, captured_sq, castling, en_passant, halfmove_clock, fullmove_number, moved_piece);
        to.mv = Some(mv);
        to.key = self.key;
    }
"""
RT = 'src/shared/runtime.rs'
PARTS = [(RT, WHOLE, "        self.keep(undo, mv);\n", 2), (RT, DOWN, KEEP + DOWN, 1)]
NOASK = [(RT, "    if n == 0 { no_moves() }\n", "", 2)]
VARIANTS = {'text': [('src/main.rs', 'id name Rustduck {version}', 'id name Rustducc {version}', 1)], 'parts': PARTS, 'noask': NOASK, 'cold': [(RT, 'cold_path();', '', None)]}
def sh(*a, **k): return subprocess.run(a, check=True, capture_output=True, text=True, **k).stdout
def build(spec, seen={}):
    if spec in seen: return seen[spec]
    ref, *var = spec.split('+'); d = f'w/{len(seen)}'; os.makedirs(d); subprocess.run(f'git archive {ref} Cargo.toml Cargo.lock src net | tar -x -C {d}', shell=True, check=True)
    for v in var:
        for f, a, b, k in VARIANTS[v]:
            t = open(f'{d}/{f}').read(); n = t.count(a)
            if not n or k and n != k: sys.exit(f'{spec}: {n} times in {f}: {a[:60]}')
            open(f'{d}/{f}', 'w').write(t.replace(a, b))
    subprocess.run(['cargo', 'build', '--release', '--quiet'], cwd=d, check=True, stderr=subprocess.DEVNULL); p = f'{d}/program'; shutil.copy(f'{d}/target/release/rustduck', p); shutil.rmtree(f'{d}/target')
    h = hashlib.sha256(open(p, 'rb').read()).hexdigest()[:12]; o = sh(p, input='bench\nquit\n'); nodes = re.search(r'Nodes searched\s*: (\d+)', o)[1]
    print(f'{spec}: {h}, bench {nodes}', flush=True)
    if nodes != '146525' or h in [x[1] for x in seen.values()]: sys.exit(f'{spec}: wrong bench, or the same file as another')
    seen[spec] = (p, h); return seen[spec]
print(sh('sysctl', '-n', 'machdep.cpu.brand_string').strip(), sh('sysctl', '-n', 'hw.ncpu').strip(), 'cpus', sh('rustc', '--version').strip())
jobs = [l.split() for l in open('docs/mac-timing.txt') if l.strip() and l[0] != '#']
for _, a, b in jobs: build(a); build(b)
for i, (s, a, b) in enumerate(jobs):
    print(f'\n{a} -> {b}', flush=True); subprocess.run([sys.executable, '.github/mac/pairs.py', '--blocks', '9999', '--max', s, '--json', f'w/{i}.json', '.github/mac/pos.txt', build(a)[0], build(b)[0]], check=True)
