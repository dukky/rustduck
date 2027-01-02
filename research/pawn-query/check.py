"""Validate UCI output and bounds of the two timing consumers."""
import re
from pathlib import Path
from struct import unpack_from
d = Path("tmp/parts")
def normalized(name):
    return re.sub(r" time [0-9]+ pv", " pv", (d/name).read_text())
for task in ["query", "bridge"]:
    assert normalized(task + ".log") == normalized("trace.log") * 48
    print(task, "matches all 48 passes")
data=(d/"main/boards.bin").read_bytes()
i=n=maximum=0
while i<len(data):
    rows,=unpack_from("<I",data,i)
    i+=4+96
    for _ in range(rows-1):
        b=unpack_from("<12Q",data,i)
        maximum=max(maximum,sum(x.bit_count() for j,x in enumerate(b) if j%6))
        i+=96
        n+=1
print(n, "probes, max nonpawns", maximum)
assert i==len(data) and n==863580 and maximum*15<=255
