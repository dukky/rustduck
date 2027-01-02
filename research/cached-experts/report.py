"""Compare each timing to the mean of its own round's two controls."""
from pathlib import Path
from statistics import median
import json
import sys

for f in sys.argv[1:]:
    rows=[json.loads(t.split(' ',1)[1]) for t in Path(f).read_text().splitlines()]
    assert all(len(r)==6 for r in rows)
    print(Path(f).name, "rounds after warmup",len(rows)-1)
    for i in (1,2,3,4,5):
        costs=[100*(r[i]/((r[0]+r[5])/2)-1) for r in rows[1:]]
        if i==5:
            costs=[100*(r[5]/r[0]-1) for r in rows[1:]]
        print(f"  {i} {median(costs):+.2f}% [{min(costs):+.2f}, {max(costs):+.2f}]")
