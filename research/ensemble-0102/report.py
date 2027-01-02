"""Report deployed scores on exported weights. Run at the worktree root."""
from pathlib import Path
from statistics import mean
import csv
import sys

names = ['base', 'fixed', 'random', 'special', 'mask', 'both', 'weak']
path = Path(__file__).with_name("summary.csv")
if "--collect" in sys.argv:
    with path.with_suffix(".pending").open("w") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["set","arm","seed","n","full","even","odd","common","pair_base1","base1","gap_cp"])
        for label in ["g19","g13","t80-mar"]:
            for name in names:
                for seed in [1,2,3]:
                    src = Path(f"tmp/ens/{name}{seed}.{label}.tsv")
                    if seed == 3 and name in ("mask", "both"):
                        continue
                    rows = [list(map(float, t.split())) for t in src.read_text().splitlines()]
                    n, *sums = map(sum, zip(*rows, strict=True))
                    assert len(sums) == 7
                    if n != {"g19":1051838, "g13":709695, "t80-mar":2000000}[label]:
                        raise ValueError(f"incomplete {src}")
                    writer.writerow([label,name,seed,int(n),*[f"{x/n:.11f}" for x in sums]])

    path.with_suffix(".pending").replace(path)
    with path.with_name("epochs.csv").open("w") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["seed", "first", "last", "logit_mean"])
        for i in range(1,4):
            src = Path(f"tmp/ens/epoch{i}.g19.tsv")
            n, first, _, _, _, pair, last, _ = map(sum, zip(*(list(map(float,t.split())) for t in src.read_text().splitlines()), strict=True))
            assert n == 1051838
            writer.writerow([i,first/n,last/n,pair/n])

with path.open() as f:
    results = {(r['set'], r['arm'],int(r['seed'])):r for r in csv.DictReader(f)}
for label in ["g19","g13","t80-mar"]:
    print(label)
    for name in names:
        arms = [row for (d,a,i), row in results.items() if d == label and a == name]
        if not arms:
            continue
        def avg(field):
            return mean(float(x[field]) for x in arms)
        gains = [100*(1-float(x["full"])/float(results[label,"base",int(x["seed"])]["full"])) for x in arms]
        print(f'{name:8} {avg("full"):.7f} {mean(gains):+.3f}% {",".join(f"{g:+.3f}" for g in gains):24} half gap {avg("gap_cp"):.1f} cp')
        if name == 'base':
            for x in arms[1:]:
                print("  free pair 1 +",x["seed"],"%.3f%%"%(100*(1-2*float(x['pair_base1'])/(float(x['full'])+float(x['base1'])))))
