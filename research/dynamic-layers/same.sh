# same.sh MILLIONS TRAINER_A TRAINER_B: both with the same switches: do all files they write agree?
cd "$(dirname "$0")"; mkdir -p same; n=0
while read -r name sw; do n=$((n+1)); for b in $2 $3; do nice -19 ./$b train --data data/train --stream-stride 3 --out same/$b.$name.bin --hidden 256 --buckets 8 --king-buckets kb8m --factorise --head pairwise-skip --mirror --epochs 1 --epoch-size ${1}000000 --lr 1e-3 --lr-end 1e-5 --lambda 0.5 --wdl-skip 4 --seed 1 --threads 2 --shuffle-buffer 1000000 --ft-clip 0.498039 --checkpoint /dev/null --rel full --rel-width 128 --rel-clip 127 --pawn-pairs near --pair-cols 16 --hot files --hot-side right $sw > same/$b.$name.log 2>&1; done
for x in "" .rel .dyn .fac .ap; do a=same/$2.$name.e1.bin$x; b=same/$3.$name.e1.bin$x; [ -f $a ] && { cmp -s $a $b && echo "$name$x same $(stat -f %z $a 2>/dev/null || stat -c %s $a) bytes" || echo "$name$x DIFFERENT"; }; done; done <<'L'
base
d2 --dyn 2 --dyn-rate 3
q2 --dyn 2 --dyn-query fixed
n2 --dyn 2 --dyn-fixed
fac --fac 1
ap --ap 32 --ap-shared --ap-flat
L
