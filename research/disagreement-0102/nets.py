"""nets.py ENGINE NET2 IN OUT VIEW: for each FEN of IN: first net, second net (both engine units), then both again on another view of the same board:
VIEW mirror (left to right) or pass (the other side to move).
ENGINE is net-mean-1231's, whose `opinion` prints both nets from scratch."""
import subprocess, sys, threading
eng, net2, src, dst = sys.argv[1:5]; view = sys.argv[5]
def other(f):
    b, s, c, ep = f.split()[:4]
    if view == 'pass': return f"{b} {'b' if s == 'w' else 'w'} {c} -"
    rows = []
    for r in b.split("/"): rows.append(r[::-1])
    return f"{'/'.join(rows)} {s} - {ep if ep == '-' else chr(ord('a') + 7 - ord(ep[0]) + ord('a') - 97) + ep[1]}"
p = subprocess.Popen([eng], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def feed():
    w = p.stdin.write
    w(f"setoption name MixFile value {net2}\nsetoption name Mix value 50\n")
    for l in open(src):
        f = l.strip(); clock = " ".join(f.split()[4:6])
        w(f"position fen {f}\nopinion\nposition fen {other(f)} {clock}\nopinion\n")
    w("quit\n"); p.stdin.close()
threading.Thread(target=feed).start()
with open(dst, "w") as o:
    row = []
    for l in p.stdout:
        t = l.split("|")
        if len(t) != 4: continue
        row += [int(t[1]), int(int(t[2]) / 2)]
        if len(row) == 4: o.write("%d %d %d %d\n" % tuple(row)); row = []
