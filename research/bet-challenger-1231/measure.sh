# measure.sh: the measured run of questions 1 and 2, then the data of question 3. Thresholds come from th.sh (chosen on the pilot): TC TRP TGP TC0
. ./th.sh; V=venv/bin/python; mkdir -p m; export GPART=1
J=(); for i in 1 2 3 4 5 6 7 8; do J+=("LOW=$TC CAND=.08 $V stream.py C m/C.$i 30$i 500 0 r" "LOW=$TRP $V stream.py R m/Rp.$i 31$i 500 0 r"); done
for i in 1 2 3; do J+=("LOW=$TGP $V stream.py G m/Gp.$i 32$i 500 0 g" "LOW=$TC0 CAND=.08 $V stream.py C0 m/C0.$i 33$i 500 0 r" "$V stream.py R m/R.$i 34$i 400 1 r" "$V stream.py G m/G.$i 35$i 400 1 g"); done
J+=("$V stream.py O m/O.1 361 150 1 r" "$V stream.py O m/O.2 362 150 1 r")
printf '%s\n' "${J[@]}" | xargs -P 4 -I{} bash -c '{}'
touch M_STREAMS
for a in 0 1 2 3; do $V judge.py m 170 $a 4 & done; wait; touch M_JUDGED
N=$($V teach.py m count | sed 's/.*for P //'); echo "P label nodes $N" >> window.out
for i in 1 2 3 4; do LAB=$N $V stream.py P m/P.$i 40$i 1000 1 r & done; wait
printf '%s\n' "LAB=100000 $V stream.py P m/Pt 499 300 1 r" "$V testset.py 0 4 16000" "$V testset.py 1 4 16000" "$V testset.py 2 4 16000" "$V testset.py 3 4 16000" | xargs -P 4 -I{} bash -c '{}'
touch M_DATA
