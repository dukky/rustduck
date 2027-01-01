#!/bin/bash
# count.sh: refreshes and their rows for each layout on the same tree (engines.py), 57 positions from games
cd ~/buckets; cp -r eng eng-count 2>/dev/null; cd eng-count
for l in ${L:-a64 m1x b5 k16 c32 n122 f128}; do
  python3 ../engines.py ../shares.txt ../lay/$l $l
  python3 - <<'P'
s = open("src/nnue.rs").read()
def r(a, b):
    global s
    assert s.count(a) == 1, (s.count(a), a)
    s = s.replace(a, b)
r("        if L::REFRESH && dst.m.refresh[pi] {\n            let mut c = cache.borrow_mut();\n", """        CNT[1].fetch_add(1, Rx);
        if L::REFRESH && dst.m.refresh[pi] {
            let mut c = cache.borrow_mut();
            CNT[2].fetch_add(1, Rx);
            let eb = &c[pi * 2 * L::KB + k.slot()].bb;
            CNT[3].fetch_add((0..2).flat_map(|c| (0..6).map(move |t| (c, t))).map(|(c, t)| (eb[c][t] ^ m.bb[c][t]).count_ones() as u64).sum::<u64>(), Rx);
""")
r("    pub(crate) fn evaluate_board(&self, board: &Board) -> i32 {\n", """    pub(crate) fn evaluate_board(&self, board: &Board) -> i32 {
        if CNT[0].fetch_add(1, Rx) % 20000 == 0 {
            eprintln!("CNT {:?}", CNT);
        }
""")
s += "\nuse std::sync::atomic::{AtomicU64, Ordering::Relaxed as Rx};\nstatic CNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];\n"
open("src/nnue.rs", "w").write(s)
P
  make EXE=../bin/c-$l 2>&1 | grep -E "^error" -A8
  (echo "setoption name Hash value 64"; while read -r f; do echo ucinewgame; echo "position fen $f"; echo "go depth 12"; done < ../g57.fen; echo quit) | ../bin/c-$l 2> ../cnt-$l.txt | grep -E "^info depth 12 " | awk '{for(i=1;i<NF;i++) if($i=="nodes") n+=$(i+1)} END {printf "nodes %d ", n}'
  echo "$l $(tail -1 ../cnt-$l.txt)"
done
