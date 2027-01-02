#!/usr/bin/env python3
"""The full-size kb64-a training run (docs/archive/kb64a-full-run.md).

prepare --machine M --route remap|full   print the pin: every input with its checksum (makes remap.bin if it is missing, trains nothing)
run --pin F --pin-sha256 H               run, or go on after a stop or a reboot (the same command)
adopt --shape S                          on the desktop: take over what a rented machine sent home, before `prepare`
status --machine M                       the last lines of the log

--shape both|h16|skip|rel256|rel512|h1024|h1024bl|h1024pp|h1024pp2 trains the same recipe with another head (SHAPES), in its own folder; without it, the net of 23 December.
Everything that differs between the desktop and a rented machine is in MACHINES. Each stage is the shipped
net's stage (experts-s4, then net-expcont) with the same data, seeds, rates and batch order; only the
king-bucket layout differs, so its logs are the control. rel256 and rel512 are `both` with relation inputs into 256 or
512 columns (--rel full, kept within a byte); their rows stand beside each net as NET.rel (docs/rel-full-run.md). Checkpoints are written four times per epoch. After
a reboot the trainer goes on with the saved weights, optimizer and rate, but with a new shuffle of the data.
"""
import argparse
import array
from datetime import datetime, timedelta, timezone
from decimal import Decimal
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import struct
import subprocess
import sys
import time

HOME = Path.home()
AGENTS, DATA, RENTED = HOME / "agent-runs", HOME / "rustduck-data", Path(os.environ.get("KB64A_BOX", "/root/kb64a"))     # KB64A_BOX: a rehearsal without a rented machine
# The only place with machine paths and settings.
MACHINES = {
    "desktop": {
        "root": AGENTS / "kb64a-full",
        "lock": AGENTS / "nets-gpu.lock",                   # shared with every other GPU job there
        "cpu": AGENTS / "q4-merge/bin/nnue-trainer",        # the reviewed trainers of the 1/10 arms a-s1 and a-s2
        "gpu": AGENTS / "q4-merge/bin/nnue-trainer-cuda",
        "remapper": AGENTS / "kb64a-full/bin/nnue-trainer",  # built from this branch; only makes remap.bin
        "manifest": AGENTS / "gpu1221/mix-files.txt",
        "val-g13": DATA / "val-g13.bin", "val-g19": DATA / "val-g19.bin", "val-t80-mar": DATA / "t80/val-t80-mar.bin",
        "init-full": DATA / "block2/Hm1.bin",
        "remap-from": Path("/mnt/e/rd-expfull2-1218/final.bin"),
        "remap-sample": AGENTS / "q4-full/sample.bin",
        "held-out": [(DATA, "val*"), (DATA / "t80", "val*"), (DATA / "t80", "*2024-03*"), (DATA, "**/leafset*")],
        "smi": "/usr/lib/wsl/lib/nvidia-smi",
        "libraries": f"{HOME}/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib",
        "prefix": ["nice", "-n", "19", "ionice", "-c", "3", "taskset", "-c", "4-7"],
        "threads": 2, "loader-threads": 0,
        "watts": 150.5,                                     # the owner's limit; read, never set
        "binaries": True,                                   # the trainers must be the reviewed files
    },
    "rented": {     # one folder, filled as the plan's "On a rented GPU" says
        "root": RENTED / "run",
        "lock": RENTED / "gpu.lock",
        "cpu": RENTED / "nnue-trainer",
        "gpu": RENTED / "nnue-trainer-cuda",
        "remapper": RENTED / "nnue-trainer",
        "manifest": RENTED / "data/sources.list",           # written by r2.py download
        "val-g13": RENTED / "val/val-g13.bin", "val-g19": RENTED / "val/val-g19.bin",
        "val-t80-mar": RENTED / "val/val-t80-mar.bin",
        "init-full": RENTED / "Hm1.bin",
        "remap-from": RENTED / "final.bin",
        "remap-sample": RENTED / "sample.bin",
        "held-out": [(RENTED / "val", "val*")],
        "smi": "nvidia-smi",
        "libraries": "",
        "prefix": [],
        "threads": 4, "loader-threads": 8,                  # as in the rented trial; the desktop's 2 and 0 halve the speed there
        "watts": None,
        "binaries": False,                                  # built there: their source is checked instead
    },
}
M = MACHINES["desktop"]     # the pin's machine once it is read
HEADS, SPLIT = AGENTS / "net-heads/run", AGENTS / "kb64a-split"
# --head, first layer width, id of the head in a checkpoint, size of a net, start loss (quantised warm start on val-g13).
SHAPES = {
    "full": {"head": "pairwise", "h1": 32, "id": 2, "bytes": 151851552},      # the run of 23 December
    "skip": {"head": "pairwise-skip", "h1": 32, "id": 3, "bytes": 151851552, "start": "0.019778",
             "init": HEADS / "skip-m1/net.bin", "sha256": "caebdb5daf41968fce88311d81a37ab6a20213ce8049179cc8cfd0167224386b"},
    "h16": {"head": "pairwise", "h1": 16, "id": 2, "bytes": 151449888, "start": "0.019951",
            "init": HEADS / "h16-m1/net.bin", "sha256": "be6313e80725976fcc8d73f60f07956b64b927ef6f326225c70abfd8c3cea706"},
    "both": {"head": "pairwise-skip", "h1": 16, "id": 3, "bytes": 151449888, "init": HEADS / "both-m1/net.bin"},      # see facts()
}
# `both` with relation inputs into that many columns; its warm start, the rows at zero. `speed`: positions per second of `both`'s, estimated for a 5090.
REL_ROWS, REL_CLIP = 75040, 127
REL_KERNELS = os.environ.get("KB64A_REL_KERNELS", "f,a")      # NNUE_CUDA_REL: the same bits as without, 28 Dec; 5 to 9% faster on the 1080 Ti
for _w, _speed in ((256, 0.82), (512, 0.70)):
    SHAPES[f"rel{_w}"] = SHAPES["both"] | {"rel": _w, "speed": _speed, "start": "0.019909", "sha256": "11a8fe29d2d3ded0d14f27120713394b7ae7b79de53a314b1f1d79cb7b337976"}
# 1,024 columns in all, half of them with relations (28 Dec): +16.8 [+11.0, +22.6] at 10+0.1 against rel512 at 1/10 scale. Its warm start is `both`'s chain at this
# width (rel-full/warm1024.sh); its checksum and start loss stand beside it in done.json. On the 1080 Ti 1.12 times rel512's speed.
SHAPES["h1024"] = SHAPES["both"] | {"hidden": 1024, "bytes": 100969760, "rel": 512, "speed": 0.78, "init": AGENTS / "rel-full/warm1024/net/net.bin"}
# h1024 with the score half of every label blended with the shipped net of 26 December (owner, 29 Dec: full-size run with the blended labels).
# The blend of the 1/10 arm net-alone: +7.0 [+1.1, +13.0] and +0.6 [-5.3, +6.5] on two seeds. Desktop only; the scores stay on E and are only read.
TEACHER_SCORES = "/mnt/e/rd-net-scores/shipped"
SHAPES["h1024bl"] = SHAPES["h1024"] | {"teacher": ["--teacher-scores", TEACHER_SCORES, "--teacher-mix", "0.15,0.55,/t80/", "--teacher-mix", "0.4,0.6"]}
# The same shape with the 906 pawn pairs on the 512 columns that the relations do not feed (docs/pawn-pairs.md): +6.2 [+2.3, +10.2] at 10+0.1, two seeds at 1/10
# scale (2 January 2027). Plain labels, as main's net.
PAIR_ROWS = 906
# They leave out the second stage: in the last two full nets it took a third of the time and brought 0.12 and 0.06% of val-g13's loss. `speed`: 0.85 of h1024's,
# as on the 1080 Ti.
SHAPES["h1024pp"] = SHAPES["h1024"] | {"pairs": True, "speed": 0.66}
# Afterwards at home, if wanted: the second stage that h1024pp leaves out, and then the rounding stage again, which must come last. It starts where that stage
# always started, from the net at the end of the first one, with its rows, a new optimizer and its own seed; so main.e32.bin, .rel and main.json are all it needs.
SHAPES["h1024pp2"] = SHAPES["h1024pp"] | {"after": "h1024pp"}
SHAPE = "full"
# The desktop's trainers with a 16-wide first layer, built from this branch (the 32-wide ones are the reviewed files of MACHINES).
NARROW = {"cpu": (SPLIT / "bin16/nnue-trainer", "53adc85e0cb8d7893e02e55a982522a3bbf1340697a9491e3f94547843642ff4"), "gpu": (SPLIT / "bin16/nnue-trainer-cuda", "1564e22e06826c2e208a928c0878d2e10770ad81d6ad8d7aa2a8789753d5263c")}
# The same with relations, built from branch net-inputs-1226.
REL_BIN = AGENTS / "rel-full/bin16"
REL_NARROW = {"cpu": (REL_BIN / "nnue-trainer", "57ce4f57236aec556d3b4e253023d19caedfb193427c4574d54a663435e55e9e"), "gpu": (REL_BIN / "nnue-trainer-cuda", "5df9f29ba1848c4966f94048d800f35fa3b2e4e4b9f721897790d5db0ae2e174")}
# The same again with blended labels, built from branch threat-teacher-1229.
TEACH_BIN = AGENTS / "teach-full/bin16"
TEACH_NARROW = {"cpu": (TEACH_BIN / "nnue-trainer", "48eff05e99e0d2413b2f5e2e9874e26afe610a9b6b5680f3bd52f9cb419e4be7"), "gpu": (TEACH_BIN / "nnue-trainer-cuda", "ebdbafe5895e613cf65f250b8516e91409f3f90d5f78ea79c0fb4cb495045bb6")}
# The trainers of the two 1/10 arms with pawn pairs (pairs-s1, pairs-s2), built from a382eea5 of branch pawn-pairs-1231; the source is tools/ here.
PAIR_BIN = AGENTS / "pawn-pairs/bin16"
PAIR_NARROW = {"cpu": (PAIR_BIN / "nnue-trainer", "c2eea13b3f8f53ea39dfe807d9f4708d2aa55af34a57ca6a697055279cd00311"), "gpu": (PAIR_BIN / "nnue-trainer-cuda", "7ac16c1138176e3c005729e7cd1979eea0b6e57a3ec6a36b5c82ae56d771f996")}
# The list of training files (gpu1221/mix-files.txt, since archived), relative to the data folder; `CHECKSUMS["sources"]` still names all 116 in their order.
SOURCE_LIST = Path(__file__).resolve().parent / "kb64a_sources.txt"
# The one file that may lie on a slow drive: pool8 moved to D on 1 January 2027 (owner); three 1/10 arms have read it there since at full speed.
ON_D = Path("/mnt/d/rustfish-archive/pool8.rfp")
SOURCE = Path(__file__).resolve().parents[1] / "tools"      # the trainers' source, for a machine that builds them
SOURCE_SHA256 = "00eb3ee6af75de1acc81737ea34ba77b5819cce9fd6594789b07c5b359815c91"
ROOT = M["root"]
RUN = ROOT                  # ROOT/<route> once the pin is read
LAYOUT, LAYOUT_ID = "kb64-a", 14
HIDDEN, BATCH = 1536, 16384      # HIDDEN, FT_WEIGHTS and FACTORISER: use() sets them for a shape of another width
N = 8541655304          # one epoch of the shipped recipe
SUB = N // 4            # one trainer epoch here: a checkpoint about every 36 minutes
NET_BYTES = 151851552
FT_WEIGHTS = 64 * 768 * HIDDEN
PARAMS, FACTORISER = NET_BYTES // 2, 768 * HIDDEN     # PARAMS with the relation rows
REL_BYTES = 0           # size of NET.rel
MIN_FREE = 22 * 1024 ** 3     # below it: a warning in the log
START_FREE = 3 * 1024 ** 3    # above MIN_FREE, to start a stage: what one writes at most
STOP_FREE = 6 * 1024 ** 3     # below it: the run stops
STALL = 15 * 60         # seconds without a progress line
POLL = 20               # seconds between looks at the log
EXIT_BUSY, EXIT_RULE = 75, 3
CHECKSUMS = {
    "cpu": "8ceba10d835b30a2b9fd069f22d8f04a4fbf2c7aa0b51b8108bdea6efeb671e7",
    "gpu": "7871169b047c8e9c089d8697b3abf8b9026cd0eb9ea188668d75b263d77c6d37",
    "sources": "5290114e79fa3e3321a3113f65f6e4bb7ed2ca670b8b661a6f59185b2213ec54",  # real name (links followed) and size of the 116 files, in order
    "val-g13": "8534f98f187cab6558d8132ad2132d8cece349d403bb64bd39ae498c25aed139",
    "val-g19": "cc197d3b6c0d5de90a9a200e436e0db1f2aeb68cea2b5b97c1ea23fe2f2fcc29",
    "val-t80-mar": "4a9e293275e1b1eab286a6073918bcd7d6de42498f999cbcd9ae99105ea7e095",
    "init-full": "ba36caaa52a1ccedcbab55cf8067a48fa07f493ab71ffad24a35a8ad9df53690",
    "init-remap": "4b9c55bd79c5bb18a2021472bae7976d71ef27b12071888726c0427e2c81facd",
    "remap-from": "a011f02a62b60f707f6bffd704443264b46e84613778fb2df9f2449854bfafa6",
    "remap-sample": "94b0db18410e2f657c3dfadfa46f76671908560a3714c9d91a44635737ed3d88",
}
D = Decimal
# ref: the shipped net's quantised val-g13 loss after each quarter-epoch count listed.
# stop: {quarter-epochs: how far above ref the run may be}; above that it stops for a decision.
# limit: a training or validation loss above this means the run has gone wrong.
STAGES = {
    "main": {"epochs": 32, "lr": "2e-4", "seed": 1, "extra": ["--factorise"], "limit": D("0.0205"),
             "ref": {4: D("0.019009"), 8: D("0.018905"), 12: D("0.018818"), 16: D("0.018712"),
                     20: D("0.018569"), 24: D("0.018473"), 28: D("0.018432"), 32: D("0.018433")},
             "stop": {8: D("0.000050"), 16: D("0.000000"), 32: D("0.000010")}},
    "cont": {"epochs": 16, "lr": "5e-5", "seed": 3, "extra": [], "limit": D("0.0200"),
             "ref": {4: D("0.018489"), 8: D("0.018465"), 12: D("0.018425"), 16: D("0.018415")},
             "stop": {4: D("0.000100"), 8: D("0.000030"), 16: D("0.000010")}},
    "qat": {"epochs": 3, "lr": "1e-5", "seed": 4, "extra": ["--ft-step", "4", "--keep-best"], "limit": D("0.0195"),
            "ref": {1: D("0.018430"), 2: D("0.018428"), 3: D("0.018408")}, "stop": {}},
}
# Other shapes are compared with the net of 23 December. Its quantised val-g13 losses; a narrower head may well be a little worse, and games
# decide about that, so only a gap no shape explains (ten times the 1/10-scale differences) stops the run.
FULL_REF = {"main": {4: "0.018895", 8: "0.018819", 12: "0.018745", 16: "0.018633", 20: "0.018504", 24: "0.018410", 28: "0.018360", 32: "0.018364"},
            "cont": {4: "0.018424", 8: "0.018390", 12: "0.018351", 16: "0.018348"}, "qat": {1: "0.018369", 2: "0.018370", 3: "0.018358"}}
SHAPE_STOP = {"main": {8: D("0.000500"), 16: D("0.000400"), 32: D("0.000400")}, "cont": {8: D("0.000400")}, "qat": {}}
# Shapes with pawn pairs are compared with main's net, whose run had the same labels, seeds, data and order: its quantised val-g13 losses (kb64a-h1024,
# main.log1, cont.log1, qat.log1). Its last stage had the second one before it.
PAIR_REF = {"main": {1: "0.018791", 2: "0.018622", 3: "0.018546", 4: "0.018497", 5: "0.018492", 6: "0.018404", 7: "0.018425", 8: "0.018362", 9: "0.018365", 10: "0.018358", 11: "0.018310", 12: "0.018295", 13: "0.018260", 14: "0.018224", 15: "0.018177", 16: "0.018225", 17: "0.018162", 18: "0.018146", 19: "0.018131", 20: "0.018084", 21: "0.018099", 22: "0.018035", 23: "0.018035", 24: "0.018034", 25: "0.018022", 26: "0.018004", 27: "0.017990", 28: "0.017977", 29: "0.017970", 30: "0.017978", 31: "0.017963", 32: "0.017968"},
            "cont": {4: "0.018018", 8: "0.018003", 12: "0.017976", 16: "0.017947"}, "qat": {1: "0.017975", 2: "0.017965", 3: "0.017958"}}
# The pairs' lead over it, the mean of the last four quarter epochs, in percent: under this at these points the run stops for a decision (at 1/10 scale
# the lead was 0.41 to 0.78 at every epoch of both seeds).
LEAD, LEAD_AT = D("0.3"), (8, 16)
REMAP_FIRST_STOP = D("0.000150")   # route A starts much further behind, so its first limit in "cont" is wider
ROUTES = {"remap": ["cont", "qat"], "full": ["main", "cont", "qat"]}
START = {"remap": "0.018906", "full": "0.019898"}   # float val-g13 loss of the init
CONTROL = ("shipped net", "the net of 23 December")
SHIPPED = {"val-g19": "0.019015", "val-t80-mar": "0.023369", "val-g13": "0.018408"}
NUM = r"([0-9.]+|-?nan|-?inf|NaN)"
EPOCH = re.compile(rf"^epoch (\d+) lr \S+ train {NUM} val {NUM} \(quantized {NUM}\)", re.M)
PROGRESS = re.compile(rf"^progress .*?([\d.]+)M pos/s overall, ETA \S+ UTC \((\d+) min\), train {NUM}", re.M)


class Stop(Exception):
    pass


class RuleStop(Stop):
    pass


def need(ok, message):
    if not ok:
        raise Stop(message)


def now():
    return datetime.now(timezone.utc)


def log(message):
    line = f"{now().isoformat(timespec='seconds')} {message}"
    print(line, flush=True)
    with (RUN / "summary.log").open("a") as f:
        print(line, file=f)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def write_json(path, value):
    tmp = path.with_name(path.name + ".tmp")
    with tmp.open("w") as f:
        f.write(json.dumps(value, indent=1, sort_keys=True) + "\n")
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp, path)


def copy_synced(src, dst, size=None):
    """Copy (the first `size` bytes of) src to dst; dst is always whole or absent."""
    left = src.stat().st_size if size is None else size
    tmp = dst.with_name(dst.name + ".tmp")
    with src.open("rb") as a, tmp.open("wb") as b:
        while left:
            block = a.read(min(left, 1 << 24))
            need(block, f"{src} is too short")
            b.write(block)
            left -= len(block)
        b.flush()
        os.fsync(b.fileno())
    os.replace(tmp, dst)


# ---------------------------------------------------------------- inputs

def before(s):
    return AGENTS / f"kb64a-{s['after']}/full/main.e32.bin"


def facts(shape):
    """(checksum, start loss) of a shape's warm start. That of `both` was made after this was written: heads-both.py put both numbers beside it,
    and full.py sends them along."""
    s = SHAPES[shape]
    if "after" in s:        # the receipt of the first stage, which came home with the net
        net = before(s)
        need(net.with_name("main.json").exists() and net.exists() and rel_of(net).exists(), f"{net}, its rows or main.json are not at home")
        r = json.loads(net.with_name("main.json").read_text())
        need(Path(r["net"]).name == net.name and sha256(rel_of(net)) == r["rel_sha256"], f"the rows of {net} are not the ones of its receipt")
        return r["sha256"], r["val-g13"]
    if "sha256" in s:
        return s["sha256"], s["start"]
    path = RENTED / f"inits/{shape}.json" if M is MACHINES["rented"] else s["init"].with_name("done.json")
    need(path.exists(), f"the warm start of {shape} is not ready ({s['init']})")
    d = json.loads(path.read_text())
    return d["sha256"], d["val_g13_quantized"]


def ready(shape):
    return "sha256" in SHAPES[shape] or SHAPES[shape]["init"].with_name("done.json").exists()


def rel_flags():
    w = SHAPES[SHAPE].get("rel")
    return ["--rel", "full", "--rel-width", str(w), "--rel-clip", str(REL_CLIP), *(["--pawn-pairs", "near"] if SHAPES[SHAPE].get("pairs") else [])] if w else []


def rel_of(net):
    return net.with_name(net.name + ".rel")


def check_rows(net):
    """The rows beside a net must be there (the trainer would start from zero without a word) and fit a byte. Their checksum, or None without --rel."""
    if not REL_BYTES:
        return None
    p, w = rel_of(net), array.array("h")
    need(p.exists() and p.stat().st_size == REL_BYTES, f"{p} is missing or has the wrong size")
    w.frombytes(p.read_bytes())
    need(max(w) <= REL_CLIP and min(w) >= -REL_CLIP, f"{p} has values beyond {REL_CLIP}")
    return sha256(p)


def drop_net(path):
    path.unlink(missing_ok=True)
    rel_of(path).unlink(missing_ok=True)


def use(machine, shape="full"):
    global M, ROOT, RUN, SHAPE, NET_BYTES, PARAMS, REL_BYTES, HIDDEN, FT_WEIGHTS, FACTORISER
    M, SHAPE = MACHINES[machine], shape
    REL_BYTES = 0
    ROUTES["full"] = ["cont", "qat"] if "after" in SHAPES[shape] else ["main", "qat"] if SHAPES[shape].get("pairs") else ["main", "cont", "qat"]
    if (width := SHAPES[shape].get("hidden", 1536)) != HIDDEN:
        HIDDEN, FT_WEIGHTS, FACTORISER = width, 64 * 768 * width, 768 * width
    if shape != "full":
        s = SHAPES[shape]
        NET_BYTES, REL_BYTES = s["bytes"], 2 * (REL_ROWS + (PAIR_ROWS if s.get("pairs") else 0)) * s.get("rel", 0)
        PARAMS = (NET_BYTES + REL_BYTES) // 2
        CHECKSUMS["init-full"], START["full"] = facts(shape)
        for x, t in STAGES.items():
            t["ref"], t["stop"] = {k: D(v) for k, v in FULL_REF[x].items() if k in t["ref"]}, SHAPE_STOP[x]
        if s.get("pairs"):
            need(machine == "desktop" or "after" not in s, f"{shape} is for the desktop only")
            for x, t in STAGES.items():
                t["ref"], t["stop"] = {k: D(v) for k, v in PAIR_REF[x].items()}, {}
        if machine == "desktop":
            M = M | {"root": AGENTS / f"kb64a-{shape}", "init-full": before(s) if "after" in s else s["init"]} | ({"manifest": SOURCE_LIST, "data": DATA} if s.get("pairs") else {})
            if s["h1"] == 16:
                for k, (path, want) in (PAIR_NARROW if s.get("pairs") else TEACH_NARROW if "teacher" in s else REL_NARROW if REL_BYTES else NARROW).items():
                    M[k], CHECKSUMS[k] = path, want
    ROOT = RUN = M["root"]


def path_of(key):
    return ROOT / "remap.bin" if key == "init-remap" else M[key]


def source_sha256():
    """Checksum of the two trainers' source files, in a fixed order."""
    h = hashlib.sha256()
    for crate in ("nnue-trainer", "nnue-trainer-cuda"):
        d = SOURCE / crate
        files = [p for p in d.rglob("*") if p.is_file() and "target" not in p.relative_to(d).parts and p.suffix != ".md"]
        for p in sorted(files, key=lambda p: p.relative_to(SOURCE).as_posix()):
            h.update(f"{p.relative_to(SOURCE).as_posix()} {sha256(p)}\n".encode())
    return h.hexdigest()


def make_remap():
    """remap.bin, the start of route A: the shipped net's first stage with its rows remapped to LAYOUT."""
    out = path_of("init-remap")
    if out.exists():
        return
    for k in ("remap-from", "remap-sample"):
        need(sha256(M[k]) == CHECKSUMS[k], f"{M[k]} is not the reviewed file")
    out.parent.mkdir(parents=True, exist_ok=True)
    part = out.with_suffix(".part")
    r = subprocess.run([*M["prefix"], str(M["remapper"]), "remap", "--net", str(M["remap-from"]), "--from", "kb16m-s4",
                        "--king-buckets", LAYOUT, "--data", str(M["remap-sample"]), "--out", str(part)],
                       capture_output=True, text=True)
    need(r.returncode == 0, f"remap failed: {r.stderr[-300:]}")
    out.with_suffix(".log").write_text(r.stdout)
    os.replace(part, out)


def make_pin(machine, route):
    if not M["binaries"]:
        need(source_sha256() == SOURCE_SHA256, f"{SOURCE} is not the reviewed trainer source")
    inputs = {}
    for k in ("cpu", "gpu", "val-g13", "val-g19", "val-t80-mar", f"init-{route}"):
        inputs[k] = {"path": str(path_of(k)), "sha256": sha256(path_of(k))}
        need(k in ("cpu", "gpu") and not M["binaries"] or inputs[k]["sha256"] == CHECKSUMS[k],
             f"{path_of(k)} is not the reviewed file")
    banned = {(p.stat().st_dev, p.stat().st_ino) for d, pattern in M["held-out"] for p in d.glob(pattern) if p.is_file()}
    need(len(banned) >= 3, "the held-out files are not where they should be")
    sources, seen, names = [], set(), hashlib.sha256()
    for line in M["manifest"].read_text().splitlines():
        p = M.get("data", M["manifest"].parent) / line     # an absolute line stays as it is
        st = p.stat()
        node = (st.st_dev, st.st_ino)
        real = p.resolve()
        need(node not in banned, f"{p} is a held-out file")
        need(not re.search(r"val|leafset|2024-03|mar", p.name + real.name), f"{p} looks like a held-out file")
        need(node not in seen, f"{p} is listed twice")
        need(real == ON_D or not str(real).startswith("/mnt/"), f"{p} is on a slow or unreliable drive")
        seen.add(node)
        names.update(f"{real.name} {st.st_size}\n".encode())
        sources.append([str(p), st.st_size, st.st_mtime_ns])
    need(names.hexdigest() == CHECKSUMS["sources"], f"{len(sources)} training files, not the 116 of the shipped net in their order")
    if "teacher" in SHAPES[SHAPE]:
        need(M is not MACHINES["rented"], "blended labels are for the desktop only")
        sums = Path(TEACHER_SCORES) / "SHA256SUMS"     # every score file's checksum
        inputs["teacher"] = {"path": str(sums), "sha256": sha256(sums)}
    more = {} if SHAPE == "full" else {"shape": SHAPE}
    return {"machine": machine, "route": route, **more, "launcher": sha256(Path(__file__).resolve()), "inputs": inputs, "sources": sources}


# ---------------------------------------------------------------- the trainer

def environment():
    extra = [k for k in os.environ if k.startswith("NNUE_")]
    need(not extra, f"unset {extra}")
    lib = {"LD_LIBRARY_PATH": M["libraries"]} if M["libraries"] else {}
    rel = {"NNUE_CUDA_REL": REL_KERNELS} if REL_BYTES else {}
    return {**os.environ, "NNUE_CUDA_HEAD_CH": "1024", **rel, **lib}


def command(pin, stage, start, out, key="gpu", smoke_val=None):
    s = STAGES[stage]
    c = M["prefix"] + [pin["inputs"][key]["path"], "train"]
    for path, _, _ in pin["sources"]:
        c += ["--data", path]
    c += ["--epochs", str(s["epochs"]), "--epoch-size", str(SUB), "--stream-stride", "4", "--loader-threads", str(M["loader-threads"]),
          "--hidden", str(HIDDEN), "--buckets", "8", "--threads", str(M["threads"]), "--head", SHAPES[SHAPE]["head"], "--batch", str(BATCH),
          "--king-buckets", LAYOUT, "--lr", s["lr"], "--lr-end", "1e-6", "--wdl-skip", "4", "--lambda", "0.5",
          "--seed", str(s["seed"]), *rel_flags(), *SHAPES[SHAPE].get("teacher", []), *s["extra"], *start, "--out", str(out)]
    if smoke_val:
        c += ["--shuffle-buffer", "1048576", "--val", str(smoke_val), "--max-batches", "8", "--checkpoint", "/dev/null"]
    else:
        c += ["--shuffle-buffer", "67108864", "--val", pin["inputs"]["val-g13"]["path"]]
    return c + (["--half"] if key == "gpu" else [])


def one(pattern, text, what):
    m = re.findall(pattern, text, re.M)
    need(len(m) == 1, f"{len(m)} lines with the {what}, one expected")
    return m[0]


def number(text, what):
    v = D(text) if re.fullmatch(r"[0-9.]+", text) else None
    need(v is not None, f"{what} is {text}")
    return v


def right_kernels(text, key):
    return ("kernels cuda (" in text) == (key == "gpu")


def kernels_agree(text):
    """NNUE_CUDA_REL_CHECK: the card's sums and gradients of the relation and pawn-pair rows against the processor's, as host() of the arms' check.sh wants it."""
    rows = [(float(d), float(top)) for d, top in re.findall(r"^rel-check .*?max diff (\S+) of ([0-9.e+-]+)", text, re.M)]
    return len(rows) >= 4 and len(rows) == text.count("rel-check") and all(d <= 1e-4 * top for d, top in rows)


def smoke(pin, stage, start, lock):
    """Eight batches on the CPU and on the GPU must agree, and the QAT export must be on its grid."""
    val = RUN / "smoke-val.bin"
    with open(pin["inputs"]["val-g13"]["path"], "rb") as f:
        val.write_bytes(f.read(32 * 32768))
    rows = {}
    made = [val]
    for name, st, key, begin in (("cpu", stage, "cpu", start), ("gpu", stage, "gpu", start), ("qat", "qat", "gpu", None)):
        out = RUN / f"smoke-{name}.bin"
        begin = begin or ["--init", str(RUN / "smoke-gpu.bin")]
        with (RUN / f"smoke-{name}.log").open("w") as f:
            r = subprocess.run(command(pin, st, begin, out, key, val), stdout=f, stderr=subprocess.STDOUT,
                               stdin=subprocess.DEVNULL, env=environment() | ({"NNUE_CUDA_REL_CHECK": "2"} if name == "gpu" and REL_BYTES else {}), pass_fds=(lock.fileno(),))
        text = (RUN / f"smoke-{name}.log").read_text()
        need(r.returncode == 0, f"smoke test {name} failed: {text[-300:]}")
        need(right_kernels(text, key), f"smoke test {name} used the wrong backend")
        need(name != "gpu" or not REL_BYTES or kernels_agree(text), "the card's rows or gradients of relations and pawn pairs are not the processor's: smoke-gpu.log")
        begin_loss = one(rf"^start val loss {NUM} \(quantized {NUM}\)", text, "start loss")
        rows[name] = [number(x, "smoke loss") for x in (*begin_loss, *one(EPOCH.pattern, text, "epoch")[1:])]
        check_rows(out)
        made += [out, *RUN.glob(f"smoke-{name}.e*.bin"), rel_of(out), *RUN.glob(f"smoke-{name}.e*.bin.rel"), out.with_suffix(".progress")]
    for a, b, tol in zip(rows["cpu"], rows["gpu"], (1, 1, 100, 30, 30)):
        need(abs(a - b) <= D(tol).scaleb(-6), f"CPU and GPU disagree: {a} and {b}")
    w = array.array("h")
    with (RUN / "smoke-qat.bin").open("rb") as f:
        w.fromfile(f, FT_WEIGHTS)
    need(max(w) <= 508 and min(w) >= -508 and not any(x & 3 for x in w), "the QAT export is off its grid")
    log(f"smoke test passed: start {rows['gpu'][0]}, CPU {rows['cpu'][3]} GPU {rows['gpu'][3]}, QAT on its grid" + (", the card's rows and gradients are the processor's" if REL_BYTES else ""))
    for p in made:
        p.unlink(missing_ok=True)


def checkpoint_seen(path, stage):
    fac = "--factorise" in STAGES[stage]["extra"]
    need(path.stat().st_size == 40 + 12 * (PARAMS + fac * FACTORISER), f"{path} has the wrong size")
    with path.open("rb") as f:
        magic, h, word, step, seen = struct.unpack("<8s4Q", f.read(40))
    need((magic, h, word) == (b"RFNNT2\0\0", HIDDEN, 8 | LAYOUT_ID << 32 | fac << 40 | SHAPES[SHAPE]["id"] << 56),
         f"{path} is from another net")
    need(step * BATCH == seen and 0 < seen < STAGES[stage]["epochs"] * SUB + BATCH, f"{path}: impossible progress")
    return seen


def gpu_state():
    r = subprocess.run([M["smi"], "--query-gpu=power.limit,temperature.gpu",
                        "--format=csv,noheader,nounits"], capture_output=True, text=True)
    m = re.match(r"\s*([\d.]+),\s*(\d+)", r.stdout)
    need(r.returncode == 0 and m, "nvidia-smi does not answer")
    return float(m[1]), int(m[2])


def free_bytes():
    s = os.statvfs(RUN)
    return s.f_bavail * s.f_frsize


def epochs_so_far(stage):
    rows = {}
    for path in sorted(RUN.glob(f"{stage}.log*"), key=lambda p: int(p.suffix[4:])):
        for k, train, val, quant in EPOCH.findall(path.read_text(errors="replace")):
            rows[int(k)] = (train, val, quant)
    return rows


def end_trainer(proc):
    if proc.poll() is None:
        proc.send_signal(signal.SIGTERM)
        try:
            proc.wait(30)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()


def control():
    return "main's net" if SHAPES[SHAPE].get("pairs") else CONTROL[SHAPE != "full"]


def lead(k):
    """Of a net with pawn pairs in the first stage: its lead over the same net without them, in percent of the loss, over the quarter epochs k-3 to k."""
    rows, ref = epochs_so_far("main"), STAGES["main"]["ref"]
    last = range(max(1, k - 3), k + 1)
    return 100 * (1 - sum(D(rows[i][2]) for i in last) / sum(ref[i] for i in last))


def stop_rule(stage, k, row, past_stop):
    s = STAGES[stage]
    if stage == "main" and SHAPES[SHAPE].get("pairs") and k in LEAD_AT and not past_stop and lead(k) < LEAD:
        raise RuleStop(f"stop rule: main {k}, lead over {control()} {lead(k):.2f}%, under {LEAD}%")
    if k in s["stop"] and not past_stop:
        gap = D(row[2]) - s["ref"][k]
        limit = REMAP_FIRST_STOP if (RUN.name, stage, k) == ("remap", "cont", 4) else s["stop"][k]
        if gap > limit:
            raise RuleStop(f"stop rule: {stage} {k} is {gap:+} against {control()}, limit {limit:+}")


def epoch_done(stage, k, row, past_stop):
    """Checks and saves one quarter epoch (one epoch of the QAT stage)."""
    s = STAGES[stage]
    for x in row:
        need(number(x, f"{stage} {k}: loss") <= s["limit"], f"{stage} {k}: loss {x} is above {s['limit']}")
    ckpt = RUN / f"{stage}.ckpt"
    need(checkpoint_seen(ckpt, stage) // SUB == k, f"{ckpt} is not the checkpoint of {stage} {k}")
    copy_synced(ckpt, RUN / f"{stage}.safe.ckpt")
    if stage == "qat":  # weights without the optimizer, for the finer output layer
        copy_synced(ckpt, RUN / f"qat.e{k}.wts", 40 + 4 * PARAMS)
    elif (k - 1) % 4:   # keep the nets of whole epochs only
        drop_net(RUN / f"{stage}.e{k - 1}.bin")
    note = ""
    if k in s["ref"]:
        gap = D(row[2]) - s["ref"][k]
        note = f", {control()} at this point {s['ref'][k]}: {gap:+}" + (f", lead {lead(k):.2f}% (mean of four)" if stage == "main" and SHAPES[SHAPE].get("pairs") else "")
    log(f"{stage} {k}/{s['epochs']}: train {row[0]} val-g13 {row[1]} (quantised {row[2]}){note}")
    stop_rule(stage, k, row, past_stop)


def later_seconds(route, stage, rate):
    left = ROUTES[route][ROUTES[route].index(stage) + 1:]
    return sum(STAGES[x]["epochs"] * SUB for x in left) / max(rate, 1e4) + 600     # a slow start is printed as 0.00M


def watch(proc, path, stage, route, past_stop):
    done, last_line, last_time, last_note = set(), "", time.time(), 0.0
    while True:
        over = proc.poll() is not None
        text = path.read_text(errors="replace")
        for k, *row in EPOCH.findall(text):
            if int(k) not in done:
                done.add(int(k))
                epoch_done(stage, int(k), row, past_stop)
        rows = list(PROGRESS.finditer(text))
        if rows:
            line = rows[-1][0]
            need(number(rows[-1][3], "training loss") <= STAGES[stage]["limit"], f"training loss {rows[-1][3]}")
            if line != last_line:
                last_line, last_time = line, time.time()
                if time.time() - last_note >= 3600:
                    last_note = time.time()
                    left = int(rows[-1][2]) * 60 + later_seconds(route, stage, float(rows[-1][1]) * 1e6)
                    eta = now() + timedelta(seconds=left)
                    watts, temp = gpu_state()
                    log(f"{stage} {line.split(' (last')[0][9:]}, whole run ends {eta:%a %H:%M} UTC, "
                        f"limit {watts:.0f} W, {temp} C, {free_bytes() / 1024**3:.0f} GB free")
                    if free_bytes() < MIN_FREE:
                        log("WARNING: under 22 GB free on /")
        need(free_bytes() > STOP_FREE, "the disk is almost full")
        if over:
            return
        need(time.time() - last_time < STALL, f"no progress for {STALL // 60} minutes")
        try:
            proc.wait(POLL)
        except subprocess.TimeoutExpired:
            pass


def run_stage(pin, stage, init, lock, args):
    receipt = RUN / f"{stage}.json"
    if receipt.exists():
        r = json.loads(receipt.read_text())
        need(sha256(r["net"]) == r["sha256"] and check_rows(Path(r["net"])) == r.get("rel_sha256"), f"{r['net']} changed")
        return Path(r["net"])
    least = MIN_FREE + (7 << 30 if REL_BYTES else START_FREE)       # with relations a checkpoint is 1.0 to 1.4 GB and is there three times
    need(free_bytes() >= least, f"{free_bytes() / 1024**3:.0f} GB free, {least >> 30} needed to start a stage")
    safe, seen = RUN / f"{stage}.safe.ckpt", 0
    start = ["--init", str(init)]
    if safe.exists():
        seen = checkpoint_seen(safe, stage)
        start = ["--resume", str(safe)]
        for k, row in epochs_so_far(stage).items():
            stop_rule(stage, k, row, args.past_stop)
    if stage == ROUTES[pin["route"]][0] or seen or not (RUN / "smoke-gpu.log").exists():     # the last: the first stage on another machine
        smoke(pin, stage, start if not seen else ["--init", str(init)], lock)
    attempt = len(list(RUN.glob(f"{stage}.log*"))) + 1
    path, out = RUN / f"{stage}.log{attempt}", RUN / f"{stage}.bin"
    log(f"{stage}: start {' '.join(start)} at {seen / 1e9:.1f} of {STAGES[stage]['epochs'] * SUB / 1e9:.1f} billion positions")
    with path.open("xb") as f:
        proc = subprocess.Popen(command(pin, stage, start, out), stdin=subprocess.DEVNULL, stdout=f,
                                stderr=subprocess.STDOUT, env=environment(), pass_fds=(lock.fileno(),))
    try:
        watch(proc, path, stage, pin["route"], args.past_stop)
    finally:
        end_trainer(proc)
    text = path.read_text(errors="replace")
    need(proc.returncode == 0, f"{stage}: the trainer ended with {proc.returncode}: {text[-300:]}")
    first = one(rf"^start val loss {NUM} \(", text, "start loss")
    if stage == ROUTES[pin["route"]][0] and not seen:
        need(abs(number(first, "start loss") - D(START[pin["route"]])) <= D("0.000001"), f"start loss {first}")
    rows = epochs_so_far(stage)
    last = STAGES[stage]["epochs"]
    need(sorted(rows) == list(range(1, last + 1)), f"{stage}: epochs {sorted(rows)}")
    best = min(rows, key=lambda k: D(rows[k][2])) if stage == "qat" else last
    net = RUN / f"{stage}.e{best}.bin"
    need(net.stat().st_size == NET_BYTES, f"{net} has the wrong size")
    rows_sha = check_rows(net)
    write_json(receipt, {"net": str(net), "sha256": sha256(net), **({"rel_sha256": rows_sha} if rows_sha else {}), "epoch": best, "val-g13": rows[best][2],
                         "attempts": attempt})
    log(f"{stage}: done, {net.name}, val-g13 {rows[best][2]}, {attempt} attempt(s)")
    for p in (RUN / f"{stage}.ckpt", safe):
        p.unlink(missing_ok=True)
    return net


def evaluate(pin, net):
    losses = {}
    for name in SHIPPED:
        c = M["prefix"] + [pin["inputs"]["cpu"]["path"], "eval", "--net", str(net), "--val", pin["inputs"][name]["path"],
                          "--buckets", "8", "--king-buckets", LAYOUT, "--threads", "2", "--head", SHAPES[SHAPE]["head"], *rel_flags()]
        r = subprocess.run(c, capture_output=True, text=True, env=environment())
        need(r.returncode == 0, f"eval failed: {r.stderr[-300:]}")
        losses[name] = one(rf"val positions \d+ loss {NUM} ", r.stdout, "loss")
    return losses


def run(args):
    global RUN, M
    raw = args.pin.read_bytes()
    need(hashlib.sha256(raw).hexdigest() == args.pin_sha256, "the pin is not the reviewed one")
    pin = json.loads(raw)
    use(pin["machine"], pin.get("shape", "full"))
    for k, v in (("threads", args.threads), ("loader-threads", args.loader_threads)):
        if v is not None:
            M = M | {k: v}
    RUN = ROOT / pin["route"]
    RUN.mkdir(parents=True, exist_ok=True)
    with M["lock"].open("a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | (0 if args.wait else fcntl.LOCK_NB))
        except BlockingIOError:
            print("the GPU lock is taken: nothing started", file=sys.stderr)
            return EXIT_BUSY
        while args.wait and subprocess.run(["pgrep", "-f", "[n]nue-trainer-cuda.* train"], stdout=subprocess.DEVNULL).returncode == 0:
            time.sleep(60)      # one without the lock
        busy = subprocess.run(["pgrep", "-f", "[n]nue-trainer-cuda.* train"], stdout=subprocess.DEVNULL).returncode
        need(busy == 1, "another GPU trainer is running")
        try:
            watts, _ = gpu_state()
            need(M["watts"] is None or watts <= M["watts"] or args.power_ok,
                 f"the card's limit is {watts:.0f} W (a reboot resets it). The owner sets 150 W on Windows; then run this again")
            need(make_pin(pin["machine"], pin["route"]) == pin, "an input or this script changed since the review")
            stored = RUN / "pin.json"
            need(not stored.exists() or stored.read_bytes() == raw, f"{RUN} holds a run with another pin")
            stored.write_bytes(raw)
            net = Path(pin["inputs"][f"init-{pin['route']}"]["path"])
            for stage in ROUTES[pin["route"]]:
                net = run_stage(pin, stage, net, lock, args)
                if stage == args.last:
                    log(f"ends after {stage}, as asked")
                    return 0
            losses = evaluate(pin, net)
            rows = check_rows(net)
            more = {"rel_sha256": rows, "rel_width": SHAPES[SHAPE]["rel"], "rel_clip": REL_CLIP} if rows else {}      # the rows: NET.rel, i16, no header
            write_json(RUN / "done.json", {"net": str(net), "sha256": sha256(net), **more, "losses": losses, "shipped": SHIPPED,
                                           "weights": str(net.with_suffix(".wts"))})
            log("DONE " + ", ".join(f"{k} {v} (shipped {SHIPPED[k]})" for k, v in losses.items()))
        except RuleStop as e:
            log(f"STOPPED {e}. The checkpoint is kept; --past-stop goes on")
            return EXIT_RULE
        except (Stop, OSError, ValueError, KeyError, struct.error) as e:
            log(f"FAILED {e}")
            return 1
    return 0


def adopt(shape):
    """The desktop goes on with a rented run: what came home must be whole, and its paths and pin are the other machine's.
    A stage that was not finished goes on from the last checkpoint that came home: same weights, optimizer and rate, but the data starts
    again in a new random order (the trainer mixes the position count into the seed), as after any resume."""
    global RUN
    use("desktop", shape)
    RUN = ROOT / "full"
    over = RUN / "rental-over.json"
    need(over.exists() and json.loads(over.read_text())["destroyed"], f"{over}: the rented machine is not confirmed gone (trial.py full attach)")
    for p in [*RUN.glob("*.part"), RUN / "ended"]:
        p.unlink(missing_ok=True)
    if (RUN / "pin.json").exists() and json.loads((RUN / "pin.json").read_text())["machine"] != "desktop":
        os.replace(RUN / "pin.json", RUN / "pin.rented.json")
    for stage in ROUTES["full"]:
        receipt, safe = RUN / f"{stage}.json", RUN / f"{stage}.safe.ckpt"
        if receipt.exists():
            r = json.loads(receipt.read_text())
            net = RUN / Path(r["net"]).name
            need(net.exists() and sha256(net) == r["sha256"] and check_rows(net) == r.get("rel_sha256"), f"{net} or its rows are missing or not the ones the rented machine wrote")
            if stage == "qat":
                need(net.with_suffix(".wts").stat().st_size == 40 + 4 * PARAMS, f"{net.with_suffix('.wts')} has the wrong size")
            write_json(receipt, r | {"net": str(net)})
            safe.unlink(missing_ok=True)
            print(f"{stage}: finished, {net.name}")
            continue
        seen = checkpoint_seen(safe, stage) if safe.exists() else 0
        print(f"{stage}: {seen / 1e9:.2f} of {STAGES[stage]['epochs'] * SUB / 1e9:.2f} billion positions are home")
        if seen and stage == "qat":     # --keep-best chooses among all three epochs
            have = [k for k in range(1, seen // SUB + 1) if (RUN / f"qat.e{k}.bin").exists() and (not REL_BYTES or rel_of(RUN / f"qat.e{k}.bin").exists()) and (RUN / f"qat.e{k}.wts").exists()]
            need(len(have) == seen // SUB, f"only epochs {have} of the last stage are home; delete {safe} to repeat the stage")
        break


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("prepare")
    a.add_argument("--machine", choices=MACHINES, required=True)
    a.add_argument("--route", choices=ROUTES, required=True)
    a.add_argument("--shape", choices=SHAPES, default="full")
    a = sub.add_parser("run")
    a.add_argument("--pin", type=Path, required=True)
    a.add_argument("--pin-sha256", required=True)
    a.add_argument("--power-ok", action="store_true", help="the owner accepts the card's present power limit")
    a.add_argument("--past-stop", action="store_true", help="go on although a stop rule fired")
    a.add_argument("--threads", type=int, help="threads that prepare batches (default: the machine's in MACHINES); the net does not depend on it")
    a.add_argument("--loader-threads", type=int, help="threads that read and unpack the data; the order of the data does not depend on it")
    a.add_argument("--last", choices=STAGES, help="end after this stage")
    a.add_argument("--wait", action="store_true", help="wait for the GPU lock instead of ending with 75")
    a = sub.add_parser("adopt")
    a.add_argument("--shape", choices=SHAPES, required=True)
    a = sub.add_parser("status")
    a.add_argument("--shape", choices=SHAPES, default="full")
    a.add_argument("--machine", choices=MACHINES, default="desktop")
    args = p.parse_args()
    try:
        if args.cmd == "prepare":
            use(args.machine, args.shape)
            need(args.shape == "full" or args.route == "full", "other shapes have only the full route")
            if args.route == "remap":
                make_remap()
            print(json.dumps(make_pin(args.machine, args.route), indent=1, sort_keys=True))
            return 0
        if args.cmd == "status":
            use(args.machine, args.shape)
            newest = max(ROOT.glob("*/summary.log"), key=lambda p: p.stat().st_mtime)
            print("".join(newest.read_text().splitlines(True)[-12:]), end="")
            return 0
        if args.cmd == "adopt":
            adopt(args.shape)
            return 0
        return run(args)
    except Stop as e:
        print(f"FAILED {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    sys.exit(main())
