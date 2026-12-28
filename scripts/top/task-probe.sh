for n in stockfish-19 gaia-4.5.2 triumviratus-9.0 incipit-0.7.0 plentychess-8.0.0 obsidian-16.0 clover-9.1; do
  timeout 300 python3 -I scripts/top/probe.py "engines/$n" || echo "$n: status $?"
done | tee out/probe.txt
