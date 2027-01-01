cd ~/agent-runs/xray-speed; mkdir -p held; R=~/agent-runs/xray
[ -f held/mask ] || rustc -O -C target-cpu=native -o held/mask mask.rs
if [ ! -f held/count ]; then (echo 'setoption name Hash value 64'; while read f; do echo ucinewgame; echo "position fen $f"; echo 'go nodes 30000'; sleep 0.25; done < g60.txt; echo quit) | XTRACE=/dev/shm/xt ./v/trace > /dev/null
python3 - <<'X'
import array
a=array.array('I'); b=open('/dev/shm/xt','rb').read(); a.frombytes(b[:len(b)//4*4]); c=array.array('I',bytes(4*55296)); i=0
while i+7<len(a):
    g,m=a[i+5],a[i+6]; i+=7
    if i+2*m>len(a): break
    for r in a[i:i+2*m]: c[r]+=1
    i+=2*m
open('held/count','wb').write(c.tobytes())
X
rm /dev/shm/xt; fi
ln -sf $R/run/xray-s1/net.bin held/m.bin
while read l; do s=$(held/mask $R/run/xray-s1/net.bin.rel held/count held/m.bin.rel $l); o="$l | $s"
for v in g13 g19; do o="$o | $(nice taskset -c 9,11 $R/bin16/nnue-trainer eval --net held/m.bin --val ~/rustduck-data/val-$v.bin --buckets 8 --king-buckets kb64-a --head pairwise-skip --rel full --rel-width 512 --xray --threads 2 2>&1 | grep -o 'loss [0-9.]*')"; done; echo "$o"; done < $1 >> held/out.txt
