# OpenBench tune, form values for /tune/new/ (not submitted)

Paste `ob-joint-1223.txt` into SPSA Input: search constants and time management in one tune.

| Field | Value |
| --- | --- |
| Dev branch / bench | the commit of `spsa-tune-fine-oldnet-1223` / 134887 |
| Dev options | Threads=1 Hash=256 |
| Dev time | 20.0+0.2 |
| Reporting / distribution | BATCHED / MULTIPLE |
| Alpha, gamma, A-ratio | 0.602, 0.101, 0.1 |
| Iterations, pairs per | 2250, 8 (36,000 games) |
| Book | UHO_Lichess_4852_v1.epd |
| Workload size, throughput, priority | 8, 1000, 0 |
| Win / draw adjudication | movecount=3 score=600 / movenumber=40 movecount=8 score=10 |
| Syzygy | DISABLED, DISABLED |
| Scale method, NPS | BASE, 490000 |

AspirationWindow, LmrTableDiv and NmpBase1024 start off today's defaults: the
40 rounds of spsa-post10 (153,600 games at 20+0.2) had clear gradients there
(t = -6.8, +5.0, +3.8), which its schedule was too short to follow.
