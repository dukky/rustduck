Study build `cheap-counts-1230` (never to be merged); results in `docs/cheap-net-2026-12-30.md` on `cheap-trainer-1230`.
UCI commands `diagopen` and `diagdone` around searches; `DIAG_OUT=log.bin DIAG_EVERY=5` logs evaluations, `DIAG_ABL=1` the value without groups of relations.

- `rows.py` (stderr of the run): changed and active rows by kind. `cls.py`, `harm.py`, `tab.py` (log.bin, numpy): share of evaluations that can be skipped, what wrong skips cost, margins.
- `ab.py`: time a node of several programs, interleaved. `timed.sh`: the same on a server with its worker stopped. `nodes.sh`: nodes to a depth.
- `g57.fen`, `g24.fen`: positions from whole games. `lazy-study.patch`: on `cheap-lazy-1230`, pays for the net without using it, or skips only where right or wrong.
