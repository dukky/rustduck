cd ~/inputdisc; export T=4
BOOK=$HOME/obworker/src/Client/Books/UHO_Lichess_4852_v1.epd
for i in 0 1 2 3; do printf "discover play $BOOK $((10800+i*200)) 200 d/play$i.txt\nquit\n" | bin/jnew > d/play$i.log 2>&1 & done; wait
date; echo "== hits in games"; grep -h -E "^evals|kings " d/play?.log
printf "discover lines $BOOK 11600\nquit\n" | bin/jnew | grep "^[0-9]*;" > d/lines.txt
python3 t/split.py d/lines.txt | awk -F';' '{print $1";"$2";0"}' > d/games.txt
python3 t/merge.py ids d/play0.txt d/play1.txt d/play2.txt d/play3.txt > d/s.txt; wc -l d/s.txt
cut -d';' -f2 d/s.txt > d/f.txt
awk 'NR%1000==1' d/f.txt | head -40 > d/h40.fen
split -n l/4 d/h40.fen d/h40.part.
for p in a b c d; do printf "discover hits d/h40.part.a$p 3000000\nquit\n" | bin/jnew > d/hits$p.log 2>&1 & done; wait
date; echo "== hits, 40 positions, 3M nodes"; grep -h -E "^evals|kings " d/hits?.log
printf "discover values d/f.txt d/v-new.txt\nquit\n" | bin/jnew > /dev/null
for e in plenty obsidian; do for k in 0 1; do timeout 2700 python3 t/judge.py bin/$e d/s.txt d/$e$k $k 2 50000 & done; done; wait
date; wc -l d/plenty? d/obsidian?
P="d/play0.txt d/play1.txt d/play2.txt d/play3.txt"
python3 t/merge.py all d/s.txt $P -- d/plenty0 d/plenty1 -- d/obsidian0 d/obsidian1 -- d/v-new.txt d/v-new.txt -- 135 135 > d/m.txt
cut -d';' -f6 d/m.txt > d/m.fen
printf "discover leaf d/m.fen d/leaf.txt\nquit\n" | bin/jnew | grep position
cut -d';' -f1 d/leaf.txt | grep / > d/leaf.fen
printf "discover values d/leaf.fen d/lv.txt\nquit\n" | bin/jnew > /dev/null
python3 t/leafdata.py d/m.txt d/leaf.txt d/lv.txt d/lv.txt > d/L.txt
./t/screen2 fit d/L.txt net=0 fams=shuffled:40000 dump=base to=d/res.txt games=d/games.txt
echo "== ceiling, end of capture line"; python3 t/ceiling.py d/L.txt d/games.txt d/res.txt
date; echo PK DONE
