#!/usr/bin/env python3
"""Runs the study with two single-thread jobs at a time. Std only.

    python3 run.py BIN DATA OUTDIR PHASE   (sweep, sweeplow, main, repair, diag, extra, catsweep, cat, cattemp, control)
"""
import os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

BIN, DATA, OUT, PHASE = sys.argv[1:5]
ARMS = ["piece", "direct", "pooled", "plain"]
LRS = ["0.003", "0.01", "0.03", "0.1"]


def parse(line):
    return dict(f.split("=", 1) for f in line.split())


def read(name):
    path = os.path.join(OUT, name + ".txt")
    return [parse(l) for l in open(path)] if os.path.exists(path) else []


def best_lr(arm, target):
    rows = [r for r in read("sweep") + read("sweeplow") if r["arm"] == arm and r["target"] == target]
    return max(rows, key=lambda r: float(r["dev"]))["lr"]


def jobs():
    if PHASE == "sweep":
        return [[a, t, "1", lr, "samples=6000000"] for t in ["a", "b"] for a in ARMS for lr in LRS]
    if PHASE == "sweeplow":
        return [[a, t, "1", lr, "samples=6000000"] for t in ["a", "b"] for a in ARMS for lr in ["0.0003", "0.001"]]
    if PHASE == "main":
        out = [[a, t, s, best_lr(a, t), "samples=18000000"] for s in "123" for t in ["a", "b"] for a in ARMS]
        return out + [[a, "alit", s, best_lr(a, "a"), "samples=18000000"] for s in "123" for a in ARMS]
    if PHASE == "repair":
        lr = best_lr("piece", "a")
        fixes = [["init=distinct"], ["soft=0.85"], ["temp=1"], ["init=distinct", "soft=0.85", "temp=1"]]
        return [["piece", "a", s, lr, "samples=18000000"] + f for f in fixes for s in "123"]
    if PHASE == "diag":
        lr = best_lr("piece", "a")
        return [["piece", "a", s, lr, "samples=18000000", "gens=oracle"] + i for i in [[], ["init=distinct"]] for s in "123"]
    if PHASE == "extra":
        # The best repair at two more rates (one seed each).
        return [["piece", "a", "1", lr, "samples=18000000", "init=distinct", "soft=0.85", "temp=1"] for lr in ["0.0003", "0.003"]]
    if PHASE == "catsweep":
        base = ["samples=4000000", "init=distinct"]
        return [["cat", "a", "1", lr] + base + g for lr in ["0.003", "0.01", "0.03", "0.1"] for g in [[], ["gens=oracle"]]]
    if PHASE == "cat":
        pick = lambda g: max((r for r in read("catsweep") if r["gens"] == g), key=lambda r: float(r["dev"]))["lr"]
        base = ["samples=12000000", "init=distinct"]
        return [["cat", "a", s, pick(g)] + base + (["gens=oracle"] if g == "oracle" else []) for s in "123" for g in ["learned", "oracle"]] + [
            ["cat", "a", "1", pick("learned"), "samples=6000000", "init=distinct", "shuffle=1"]
        ]
    if PHASE == "cattemp":
        lr = max((r for r in read("catsweep") if r["gens"] == "learned"), key=lambda r: float(r["dev"]))["lr"]
        return [["cat", "a", s, lr, "samples=12000000", "init=distinct", "temp=1", "soft=0.7"] for s in "123"]
    if PHASE == "control":
        return [[a, "a", "1", best_lr(a, "a"), "samples=6000000", "shuffle=1"] for a in ARMS] + [
            [a, "c", "1", lr, "samples=6000000"] for a in ["plain"] for lr in LRS
        ]
    sys.exit("unknown phase")


def run(args):
    r = subprocess.run(["nice", "-n", "19", BIN, DATA] + args, capture_output=True, text=True, check=True)
    with open(os.path.join(OUT, PHASE + ".txt"), "a") as f:
        f.write(r.stdout)
    print(r.stdout.strip(), flush=True)


os.makedirs(OUT, exist_ok=True)
with ThreadPoolExecutor(2) as pool:
    list(pool.map(run, jobs()))
