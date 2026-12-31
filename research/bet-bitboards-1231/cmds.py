# cmds.py GAMES OUT.bin FIRST N NODES > commands : one random position a game, N games from FIRST on, a logged search each
import sys, random
f, o, a, n, nodes = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5]
r = random.Random(a); g = 0; ply = 0; cur = []
def out(g, c):
    if a <= g < a + n: print("ucinewgame\nposition fen %s\ngo nodes %s" % (r.choice(c), nodes))
print("setoption name Hash value 16\nbitlog %s %d" % (o, a))
for l in open(f):
    w = l.split('|')[0].strip(); v = w.split()
    if len(v) != 6: continue
    now = int(v[5]) * 2 + (v[1] == 'b')
    if now <= ply:
        out(g, cur); cur = []; g += 1
    ply = now; cur.append(w)
print("bitlogstat\nquit")
