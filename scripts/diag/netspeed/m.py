#!/usr/bin/env python3
"""m.py OUT.json ROUNDS ROUNDS_PER_BLOCK DEPTH EVENTS name=binary[,ENV=val...] ...
Interleaved bench runs of persistent engines; user-mode counters (or CPU time when EVENTS=time)."""
import ctypes, json, os, random, re, resource, shutil, struct, subprocess, sys, time
D = os.path.dirname(os.path.abspath(__file__))
def counter(pid, typ, config):
    flags = 1 | 1 << 1 | 1 << 5 | 1 << 6 | 1 << 12
    attr = struct.pack("IIQQQQQ", typ, 112, config, 0, 0, 3, flags).ljust(112, b"\0")
    libc = ctypes.CDLL(None, use_errno=True)
    fd = libc.syscall(298, ctypes.create_string_buffer(attr, 112), pid, -1, -1, 0)
    return fd if fd >= 0 else sys.exit("perf_event_open " + os.strerror(ctypes.get_errno()))
def ev(s):
    return {"cyc": (0, 0), "ins": (0, 1)}.get(s) or (4, int(s, 16))
class Eng:
    def __init__(self, binary, env, events, tmp, i):
        copy = f"{tmp}/run{i:02d}"; shutil.copy(binary, copy)
        e = dict(os.environ, **env)
        self.p = subprocess.Popen(["/bin/sh", "-c", 'read x; exec "$0"', copy], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, env=e)
        self.events = events
        self.fds = [] if events == ["time"] else [counter(self.p.pid, *ev(x)) for x in events]
        self.p.stdin.write("go\n"); self.bench(1, False); os.unlink(copy)
        s = open(f"/proc/{self.p.pid}/smaps_rollup").read()
        self.huge = int(re.search(r"AnonHugePages:\s+(\d+)", s).group(1)) // 1024
    def read(self):
        if not self.fds:
            return [time.clock_gettime_ns(((~self.p.pid) << 3) | 2)]  # CPU time of the whole process
        o = []
        for fd in self.fds:
            v, en, ru = struct.unpack("QQQ", os.read(fd, 24))
            if ru < en * 0.999: sys.exit("multiplexed")
            o.append(v)
        return o
    def bench(self, depth, check=True):
        a = self.read(); self.p.stdin.write(f"bench {depth}\n")
        rep = None
        for l in self.p.stdout:
            if l.startswith("REPLAY"):
                x = l.split(); rep = (x[1], x[3])
            m = re.match(r"(\d+) nodes \d+ nps", l)
            if m:
                if check and rep and rep[0] != rep[1]: sys.exit(f"replay mismatch {rep}")
                return [int(m.group(1))] + [y - x for x, y in zip(a, self.read())]
        sys.exit("engine died")
    def close(self):
        self.p.stdin.write("quit\n"); self.p.stdin.close(); self.p.wait()
out, rounds, rpb, depth, events = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), sys.argv[5].split(",")
arms = []
for a in sys.argv[6:]:
    n, r = a.split("=", 1); b, *env = r.split(",")
    arms.append((n, f"{D}/{b}", dict(x.split("=", 1) for x in env)))
tmp = f"{D}/t{os.getpid()}"; os.mkdir(tmp); res = {"events": events, "blocks": []}
try:
    for k in range(0, rounds, rpb):
        if os.path.exists(f"{D}/STOP") or time.strftime("%H%M", time.gmtime()) in [f"02{m:02d}" for m in range(36, 60)]: break
        random.shuffle(arms)
        eng = {n: Eng(b, e, events, tmp, i) for i, (n, b, e) in enumerate(arms)}
        blk = {"huge": {n: x.huge for n, x in eng.items()}, "rounds": []}
        for _ in range(rpb):
            o = list(eng); random.shuffle(o)
            blk["rounds"].append({n: eng[n].bench(depth) for n in o})
        for x in eng.values(): x.close()
        res["blocks"].append(blk); json.dump(res, open(out, "w"))
finally:
    os.rmdir(tmp)
