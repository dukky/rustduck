cd ~/judge1229; N=~/obworker/src/Client/Networks
until grep -q BUILDDONE setup.log; do sleep 5; done
for n in $(grep -o "nets/[0-9A-F]*" arms.txt | cut -c6- | sort -u); do [ -e nets/$n ] || ln -s $N/$n nets/$n; [ -s nets/$n ] || echo MISSING $n; done
cp sf/stockfish/stockfish-linux-x86-64-universal bin/sf19
(cd src; git checkout -q -f $(grep ^c93 ../shas.txt); python3 ../seedpatch.py . && PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$HOME/judge1229/target cargo build --release --quiet && cp ../target/release/rustduck ../bin/c93noise)
for s in 0 1 2; do echo noise $s $(echo bench | RUSTDUCK_ENOISE=$s bin/c93noise | tail -1); done
for p in 0 1 2 3; do python3 pos.py $p 4 2500 & done; wait
cat pos_?.txt | sort -t';' -k1n -k2n > pos_all.txt
python3 - <<'P'
import random
L=[l for l in open('pos_all.txt')]; G={}
for l in L: G.setdefault(l.split(';')[0],[]).append(l)
g=sorted(G,key=int); random.Random(5).shuffle(g); open('pos.txt','w').writelines(l for x in g for l in G[x]); print('games',len(g),'positions',len(L))
P
echo PREPDONE
