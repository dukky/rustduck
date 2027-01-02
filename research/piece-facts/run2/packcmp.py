"""packcmp.py NET JOINED: the joined file against net_pack.py's rows for the same trainer net, byte for byte."""
import os, sys
sys.path.insert(0, os.path.expanduser("~/agent-runs/piece-narrow/src/scripts"))
import net_pack
net, raw = open(sys.argv[1], "rb").read(), open(sys.argv[1] + ".rel", "rb").read()
if net + net_pack.rows_to_engine(raw, net, b"", 64, **({"files": "right"} if len(raw) in (76018 * 1024, 76410 * 1024) else {})) != open(sys.argv[2], "rb").read():
    sys.exit("join.py and net_pack.py differ")
print("PACK join.py and net_pack.py: the same file")
