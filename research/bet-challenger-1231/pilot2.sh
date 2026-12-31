V=venv/bin/python; mkdir -p p2
$V forecast.py fit p1/R p1/G p1/C0r > forecast.log 2>&1 && $V rescore.py p1/R p1/G p1/C0r p1/O || exit 1
$V stream.py C p2/Cr 201 900 1 r & $V stream.py C p2/Cg 202 900 1 g & WIDE=10 MARG=.08 $V stream.py C p2/Cw 203 900 1 r & $V stream.py O p2/Og 204 300 1 g & wait
for d in p1 p2; do for a in 0 1 2 3; do $V judge.py $d 500 $a 4 & done; wait; done
