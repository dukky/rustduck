"""smp-check.py ENGINE NETS THREADS PLIES NODES: self-play-like game on one engine; every best move checked with
python-chess, simulations against the budget, memory (RSS) every 20 searches."""
import os, re, subprocess, sys, random
import chess
eng, nets, T, plies, nodes = sys.argv[1], sys.argv[2], *map(int, sys.argv[3:6])
env = {**os.environ, "MCTS_NET": nets + "/p1b.mcn", "MCTS_VNET": nets + "/v1.mcn", "MCTS_QMODE": "1", "MCTS_ROOTPUCT": "1", "MCTS_NRESOLVE": "1",
       "MCTS_NNUE_SCALE": "309", "MCTS_CONVERT": "0", "MCTS_PARSTAT": "1"}
for x in sys.argv[6:]:
    k, v = x.split("="); env[k] = v
early = env.get("MCTS_EARLYSTOP") != "0"
p = subprocess.Popen([eng], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, bufsize=1, env=env)
def send(s): p.stdin.write(s + "\n")
log = open(env["LOG"], "w") if "LOG" in env else None
def until(w):
    out = []
    for l in p.stdout:
        if log: log.write(l)
        out.append(l.strip())
        if l.startswith(w): return out
    sys.exit(f"DIED: {out[-3:]} exit {p.wait()}")
send("uci"); until("uciok"); send(f"setoption name Threads value {T}"); send("isready"); until("readyok")
b, rnd, games, bad, n, short = chess.Board(), random.Random(T), 1, 0, 0, 0
rss = []
def mb(): return int(subprocess.run(["ps", "-o", "rss=", "-p", str(p.pid)], capture_output=True, text=True).stdout) // 1024
while n < plies:
    if b.is_game_over(claim_draw=True):
        b = chess.Board(); games += 1; send("ucinewgame")
        for _ in range(4): b.push(rnd.choice(list(b.legal_moves)))
        continue
    send("position startpos" + (" moves " + " ".join(m.uci() for m in b.move_stack) if b.move_stack else ""))
    send(f"go nodes {nodes}"); out = until("bestmove"); n += 1
    m = chess.Move.from_uci(out[-1].split()[1]); assert m in b.legal_moves, (b.fen(), m)
    st = [l for l in out if l.startswith("par:")]; assert len(st) == 1, out
    sims = int(re.search(r"sims: (\d+)", st[0])[1])
    assert sims <= nodes, sims
    if sims < nodes:
        short += 1
        assert early or "Full" in st[0], st
    b.push(m)
    if n % (plies // 8) == 0: rss.append((n, games, mb(), int(re.search(r"nodes (\d+)", st[0])[1])))
send("quit"); rest = p.stdout.read(); assert p.wait(timeout=10) == 0
if log: log.write(rest); log.close()
print(f"T={T}: {n} searches of {nodes}, {games} games, all moves legal, {short} stopped early; (search, game, RSS MB, tree nodes): {rss}")
