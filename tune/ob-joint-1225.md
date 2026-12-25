# Next joint tune, form values for /tune/new/ (not submitted)

Inputs: `ob-joint-1225.txt`, 20 parameters. On top of main: nothing.

| Field | Value |
| --- | --- |
| Dev branch / bench | the commit of `spsa-1225-main` / 137136 |
| Dev options, time | Threads=1 Hash=256, 20.0+0.2 |
| Reporting / distribution | BATCHED / MULTIPLE |
| Alpha, gamma, A-ratio | 0.602, 0.101, 0.1 |
| Iterations, pairs per | 1500, 8 (24,000 games) |
| Book, workload size, throughput | UHO_Lichess_4852_v1.epd, 8, 1000 |
| Win / draw adjudication | movecount=3 score=600 / movenumber=40 movecount=8 score=10 |
| Syzygy | DISABLED, DISABLED |
| Scale method, NPS | BASE, 490000 |
