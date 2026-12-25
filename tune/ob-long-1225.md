# Long-game tune of deep values, form for /tune/new/ (not submitted)

Inputs: `ob-long-1225.txt`, 9 parameters, all starting at 0 (= main).

| Field | Value |
| --- | --- |
| Dev branch / bench | the commit of `spsa-1225-long` / 137136 |
| Dev options, time | Threads=1 Hash=256, 40.0+0.4 |
| Reporting / distribution | BATCHED / MULTIPLE |
| Alpha, gamma, A-ratio | 0.602, 0.101, 0.1 |
| Iterations, pairs per | 1200, 8 (19,200 games) |
| Book, workload size, throughput, priority | UHO_Lichess_4852_v1.epd, 8, 1000, 1 |
| Win / draw adjudication | movecount=3 score=600 / movenumber=40 movecount=8 score=10 |
| Syzygy | DISABLED, DISABLED |
| Scale method, NPS | BASE, 490000 |
