# same.sh TRAINER_A TRAINER_B: half a million positions each: do all files they write agree? base, --dyn, one tree, lanes
mkdir -p same; while read -r n sw; do for b in $1 $2; do nice -19 ./$b train --data data/train --stream-stride 3 --out same/$b.$n.bin --hidden 256 --buckets 8 --king-buckets kb8m --factorise --head pairwise-skip --mirror --epochs 1 --epoch-size 500000 --lr 1e-3 --lr-end 1e-5 --lambda 0.5 --wdl-skip 4 --seed 1 --threads 2 --shuffle-buffer 1000000 --ft-clip 0.498039 --checkpoint /dev/null --rel full --rel-width 128 --rel-clip 127 --pawn-pairs near --pair-cols 16 --hot files --hot-side right --fac 1 --fac-plain --fac-rate 3 $sw > same/$b.$n.log 2>&1; done
for x in "" .rel .dyn .fac .tree; do a=same/$1.$n.e1.bin$x; b=same/$2.$n.e1.bin$x; [ -f $a ] && { cmp -s $a $b && echo "$n$x same $(stat -f %z $a 2>/dev/null || stat -c %s $a)" || echo "$n$x DIFFERENT"; rm -f $a $b; }; done; rm -f same/$1.$n.bin same/$2.$n.bin same/$1.$n.bin.rel same/$2.$n.bin.rel; done <<'L'
base
d2 --dyn 2 --dyn-rate 3
lines --tree lines --tree-width 12 --tree-rate 10
lanes --tree lanes --tree-width 64 --tree-rate 3
L
