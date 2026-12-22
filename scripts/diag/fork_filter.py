import glob, gzip, json
o = open("data/ev.rows", "w"); gs = []
for p in sorted(glob.glob("data/ci/*/j*.rows.gz") + glob.glob("data/e[0-9].rows")):
    op = (lambda: gzip.open(p, "rt")) if p.endswith("gz") else (lambda: open(p))
    done = {json.loads(l)["g"] for l in open(p[:p.index(".rows")] + ".roots")}
    gs += done
    keep = {tuple(l.split(None, 3)[1:3]) for l in op() if l[0] == "A"}
    for l in op():
        if l[0] != "G":
            f = l.split(None, 3)
            if tuple(f[1:3]) in keep and int(f[1]) in done:
                o.write(l)
o.close(); assert len(gs) == len(set(gs)); print("games", len(gs), "max", max(gs))
