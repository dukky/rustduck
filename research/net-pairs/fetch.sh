#!/bin/bash
# fetch.sh LOG, on the Mac: streams slices from the desktop straight to nuremberg (nothing is stored here), once, while the card trains. Terms of the coordinator, 1 January 14:45 UTC:
# pf-s2 trains steadily; 8 MB/s; stop at the first reading below 85% of its speed or any error; 15 minutes at most. slice.py keeps to them on the desktop itself.
V="$HOME/rustduck-data/vssh nuremberg"; D=$HOME/rustduck-data/dssh; R=/home/andreas/rustduck-data; S=$(base64 < "$(dirname "$0")/slice.py" | tr -d '\n'); LOG=$1
L=$($D "grep -oE '[0-9.]+M pos/s .last' $LOG | tail -10 | cut -dM -f1 | tr '\n' ' '"); RATE=$(python3 -c "import sys; v=[float(x) for x in sys.argv[1].split()]; m=sorted(v)[len(v)//2]; print(m if len(v)==10 and min(v)>0.85*m else 0)" "$L")
echo "card before: $L-> $RATE"; [ "$RATE" != 0 ] || { echo "not steady: nothing copied"; exit 1; }
END=$(( $(date +%s) + 900 )); $V 'mkdir -p ~/netpairs/data/train8'
$D "echo $S | base64 -d > /dev/shm/slice-np.py"
for x in "t80/t80-2024-04-apr 1700" "t80/t80-2024-05-may 1700" "t80/t80-2024-06-jun 1700" "local/D2006 620" "local/D2010 620" "local/D2014 620" "local/D2025 620" "local/D2030 620" "local/D2036 620" "local/D2041 620" "local/D2050 620" "local/D2053 620" "local/D2071 620" "ci9/s75 220" "ci9/s80 220" "ci9/s90 220" "ci9/s98 220"; do
  set -- $x; n=$(basename $1).rfp
  $D "timeout $(( END - $(date +%s) + 5 )) nice -n 19 ionice -c3 python3 -I /dev/shm/slice-np.py $LOG $RATE $END $R/$1.rfp $2" | $V "cat > ~/netpairs/data/train8/$n"; c=${PIPESTATUS[0]}
  echo "$(date -u +%T) $n code $c"; [ $c = 0 ] || break
done
$D 'unlink /dev/shm/slice-np.py; pgrep -f "^python3 -I /dev/shm/slice-np.py" || echo "no copy left"'; $V 'du -sh ~/netpairs/data/train8; ls ~/netpairs/data/train8 | wc -l'; echo "OVER, code $c"
