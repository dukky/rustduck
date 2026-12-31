#!/bin/bash
cd ~/netgap; for p in lc0 games; do rm -f st/$p/reckless-0.9.0; python3 static.py pos/$p.fen st/$p reckless-0.9.0; done; ~/netgain/venv/bin/python score.py > score.txt 2>&1
