cd ~/agent-runs/speed/sp-loop
for r in 1 2 3; do
 for p in avx512 avx2; do
  if [ $p = avx512 ]; then B=native; E=""; else B=v3; E="RUSTDUCK_NO_AVX512=1 RUSTDUCK_NO_VNNI=1"; fi
  printf 'bench 15\nquit\n' > in15
  ~/agent-runs/speed/slot.sh env $E ./$1/$B < in15 2>/dev/null | grep -E "^prof|SIMD|Nodes" > out.$1.$p.$r
 done
done
grep -h "switch\|SIMD\|second" out.$1.*
