"""leafdata.py DATA LEAF NEWVAL OLDVAL > data at the end of the capture line. LEAF: `fen;plies` a line of DATA (`discover leaf`);
values of both nets at these positions (`discover values`, '-' lines left out). An odd number of plies turns the side round."""
import sys
v = [iter([l.strip().split(";")[0] for l in open(f)]) for f in sys.argv[3:5]]
for l, m in zip(open(sys.argv[1]), open(sys.argv[2])):
    fen, n = m.strip().split(";")
    if fen == "-": continue
    w = l.strip().split(";"); a, b = (next(x) for x in v)
    if int(n) % 2: w[6], w[7], w[3] = f"{1 - float(w[6]):.5f}", f"{1 - float(w[7]):.5f}", str(-int(w[3]))
    w[4] = "-"
    w[5] = fen; w[10] = w[11] = a; w[12] = w[13] = b
    print(";".join(w))
