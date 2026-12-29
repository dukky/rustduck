# prof.sh "options" : where the time goes, by function, in one 6 s search
cd ~/shared1229
(printf "setoption name Hash value 64\nsetoption name Threads value 8\n$1\nposition fen r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N2N2/PP2BPPP/R1BQ1RK1 w - - 0 9\ngo movetime 200\nposition fen r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N2N2/PP2BPPP/R1BQ1RK1 w - - 0 9\ngo movetime 6000\n"; sleep 7; echo quit) | ./sym-bin | tail -2 &
sleep 0.7; sudo perf record -e cpu-clock -F 999 -g -o /tmp/st.perf -p $(pgrep -x sym-bin) -- sleep 5 > /dev/null 2>&1; wait
sudo perf report -i /tmp/st.perf --no-children -g none --sort sym --percent-limit 0.6 2>/dev/null | grep -v "^#" | grep . | head -30
