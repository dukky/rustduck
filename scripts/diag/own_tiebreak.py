"""Replay bet 4C with matched node counts. Argument: bet-second-opinion-1231-data.tgz."""
import json
from math import exp
import sys
import tarfile

from peer_choices import interval, JUDGES


def load(path):
    with tarfile.open(path) as archive:
        def rows(name):
            with archive.extractfile(name + ".txt") as src:
                for line in src:
                    yield line.decode().rstrip().split("\t")

        scales = json.load(archive.extractfile("judge-scales.json"))
        values = {}
        for name in ("arch", "judged"):
            for key, a, b in rows(name):
                if "None" not in (a, b):
                    v = sum(0.5 / (1 + exp(min(40, int(cp) / scales[j])))
                            for cp, j in zip((a, b), JUDGES))
                    values.setdefault(key, v)
        values.update(json.load(archive.extractfile("ends.json")))
        traces = {k: [m.split(":") for m in line.split()]
                  for k, _, _, _, line in rows("out/main")}
        moves = {name: {k: m for k, m, *_ in rows("out/" + name)}
                 for name in ("rel512c", "lc0kb64", "rel512c-100", "lc0kb64-100")}
        moves["rd11"] = {k: m for e, k, m, _ in rows("peers") if e == "rd11.100000"}
    return values, traces, moves


def replay(values, traces, moves, scout, tie, price, tie_price):
    def main(k, budget):
        return next(row[3] for row in reversed(traces[k]) if int(row[1]) <= budget)

    actions = []
    for k in traces:
        a, b, c = main(k, 100000), moves[scout][k], moves[tie][k]
        action = 0 if a == b else 1 if a == c else 2 if b == c else 3
        actions.append((k, action, a, b))
    counts = [sum(action == j for _, action, _, _ in actions) for j in range(4)]
    cost = 100000 + price + (tie_price * sum(counts[1:]) + 400000 * counts[3]) / len(actions)
    print(scout, tie, "budget", cost, "counts", counts)
    switches = [[], [], [], []]
    paid, deep = [], []
    for k, action, a, b in actions:
        def value(move):
            return values.get(k + "|" + move)

        if action and None not in (value(a), value(b)):
            switches[action].append((k, value(b) - value(a)))
            if action == 2:
                deep.append((k, value(main(k, 500000)) - value(b)))
        picked = [a, a, b, main(k, 500000)][action]
        ref = main(k, cost)
        if None not in (value(picked), value(ref)):
            paid.append((k, value(picked) - value(ref)))
    for name, sample in zip(("backs main", "backs scout", "third move", "deep over backed scout",
                             "rule over equal price"), switches[1:] + [deep, paid]):
        print(name, len(sample), interval(sample),
              *(interval([(k, x) for k, x in sample if k.startswith(p)]) for p in ("g|", "t|")))


if __name__ == "__main__":
    data = load(sys.argv[1])
    replay(*data, "rel512c", "lc0kb64", 67500, 30750)
    replay(*data, "rel512c-100", "lc0kb64-100", 270000, 123000)
    replay(*data, "rd11", "lc0kb64-100", 80000, 123000)
