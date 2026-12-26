#!/usr/bin/env python3
"""match.py ARM [--control a-s1|a-s2] [--go]: on the OpenBench server, after ship.sh.

Without --go it prints the match and does nothing. With --go it uploads the net (unless it is there) and submits
4,000 games at 100,000 fixed nodes against the control: the settings of the net-mix games. The arm's engine is the control's plus the reader of the extra rows (net-inputs-games-1226)."""
import json, os, re, sys

E = "54b8bd2b82dd6ef03ec084f932ff65ba5670ca76"  # branch games-kb64-a-1223, the control's side
CONTROL = {"a-s1": ("E83380EB", "148903"), "a-s2": ("C4C4D101", "142573")}
arm = sys.argv[1]
ctl = sys.argv[sys.argv.index("--control") + 1] if "--control" in sys.argv else "a-s1"
rec = json.load(open(os.path.expanduser(f"~/net-inputs/{arm}.json")))
net, name = rec["sha256"][:8].upper(), f"1226-inputs-{arm}"
cnet, cbench = CONTROL[ctl]
repo = "https://github.com/dukky/rustduck"
form = {"dev_engine": "Rustduck", "base_engine": "Rustduck", "dev_repo": repo, "base_repo": repo, "dev_branch": rec["engine"], "base_branch": E,
        "dev_bench": rec["bench"], "base_bench": cbench, "dev_network": net, "base_network": cnet,
        "dev_options": "Threads=1 Hash=256", "base_options": "Threads=1 Hash=256", "dev_time_control": "N=100000", "base_time_control": "N=100000",
        "book_name": "UHO_Lichess_4852_v1.epd", "test_mode": "GAMES", "test_max_games": "4000", "test_bounds": "N/A", "test_confidence": "N/A",
        "win_adj": "movecount=3 score=600", "draw_adj": "movenumber=40 movecount=8 score=10", "syzygy_wdl": "DISABLED", "syzygy_adj": "DISABLED",
        "scale_method": "BASE", "scale_nps": "490000", "priority": "2", "throughput": "1000", "workload_size": "16", "upload_pgns": "FALSE",
        "isa_regex": "", "uarch_regex": "",
        "info": f"New net inputs, arm {arm} v control {ctl}, 1/10-scale nets, 100k nodes (docs/net-inputs-1226.md, branch net-inputs-1226)"}
print(json.dumps(form, indent=1))
if "--go" not in sys.argv:
    sys.exit("printed only; --go uploads and submits")
import requests
S = "http://127.0.0.1:8000"
s = requests.Session()
s.headers["Connection"] = "close"
s.get(S + "/login/")
token = lambda: s.cookies.get("csrftoken")
s.post(S + "/login/", data={"username": "admin", "password": open(os.path.expanduser("~/.ob-admin")).read().strip(), "csrfmiddlewaretoken": token()},
       headers={"Referer": S + "/login/"})
if net not in s.get(S + "/networks/Rustduck/").text:
    with open(os.path.expanduser(f"~/net-inputs/{arm}.bin"), "rb") as f:
        r = s.post(f"{S}/networks/Rustduck/UPLOAD/{name}/", data={"csrfmiddlewaretoken": token(), "engine": "Rustduck", "name": name},
                   files={"netfile": (name, f)}, headers={"Referer": S + "/newNetwork/"})
    if net not in s.get(S + "/networks/Rustduck/").text:
        sys.exit(f"upload failed, status {r.status_code}")
r = s.post(S + "/test/new/", data={"csrfmiddlewaretoken": token(), **form}, headers={"Referer": S + "/test/new/"})
print(r.status_code, r.url, re.findall(r"error[^>]*>([^<]{3,150})<", r.text)[:3])
