# What rented machines are worth, 29 December 2026

Prices of one morning on Vast; "guaranteed" cannot be taken back, "interruptible" can. All tests together cost about 60 cents.

## Many cores, for matches and tuning
Speed: many copies of main (net with attack inputs, 89 MB a copy) think at once for 9 seconds, Hash 64 (`scripts/vast_cpu/cputest.py`).

| Machine | games at once | million nodes/s | each, thousand | $ an hour | million nodes/s for a dollar |
|---|---|---|---|---|---|
| **EPYC 7B12 (64 cores, Zen 2), 256 GB, Denmark** | 64 | 39.9 | 623 | 0.37 interruptible | **108** |
| the same | 96 | 42.1 | 438 | | 114 |
| 2 x Xeon E5-2698 v4 (40 cores, 80 threads, 2016), 256 GB, Norway (used for the tune, 10:44 UTC) | 60 | about 18.8, from one 8 s search beside 60 games | 314 | 0.153 interruptible | **123** |
| EPYC 7B13 (64 cores, Zen 3), 512 GB, Quebec | 64 | 44.3 | 693 | 0.87 guaranteed, 0.21 interruptible | 51 |
| the same | 128 | 62.2 | 486 | | **71** guaranteed |
| the same | 192, 256 | 32.7, 29.0 | 170, 113 | | too many games: slower |
| 2 x EPYC 9J14 (192 cores, Zen 4, AVX-512), 128 GB, Canada | 48, 96, 192, 288, 384 | 32, 26, 46, 65, **168** | 671 to 226, then 437 | 1.17 interruptible | 143, **if the last figure holds** |
| 2 x EPYC 7C13 (128 cores, Zen 3), **64 GB**, UK | 76 (OpenBench's own test) | 3.1 | 41 | 0.22 interruptible | **not known:** only OpenBench's benchmark was read, see below |

**Our own machines** by OpenBench's figure with every thread busy: the eight servers together about 22 million nodes/s (Zen 5 server, 8 cores: 6.6; seven Intel servers of 4 or 6 cores: 1.5 to 2.7 each), the desktop 4.6 with 4 threads.
The two measures are not the same test (benchmark positions against one middlegame position), so read ratios to about 30%.

- **One EPYC 7B12 is worth about twice our eight servers together,** for 37 cents an hour. The Zen 5 server costs about 6.5 cents an hour by the month for 6.6 million, about 100 for a dollar: the rented machines are no cheaper for steady work, but come by the hour.
- **Memory decides, not cores.** Every engine has its own copy of the net and its own hash table. Look for at least 2 GB a core and one game a core; more games than cores gain a little (7B12) or lose half (7B13 beyond 128).
- **OpenBench's speed figure is wrong on machines with many games.** Its benchmark lasts a fraction of a second and starts once a thread at the same moment, so it mostly times the start. On the 40-core Xeon it said 137k nodes/s an engine; an 8-second search with all games running gave 314k. On our 6-core server both gave about 410k.
  OpenBench stretches the clock by this figure, so games there lasted 2.3 times too long. Cure used: a floor of the measured speed in the rented client's `bench.py`. The verdict on the UK machine (41k) rested on the same benchmark and does not stand; it was not repeated.
- The 192-core machine was not understood: its speed jumped with the last step, perhaps its clocks were still rising. With 128 GB it holds about 200 games. Repeat before relying on it, with the largest number of games first.
- **Interruptible machines can go within minutes** (the first Quebec one after six, at 12% above the least bid). OpenBench loses only the games in progress, but a new machine needs 1 to 3 minutes of setup.
- An offer's reliability, memory and price of traffic (0.3 to 5 cents a GB) matter as much as its price.
- Not tried: one shared copy of the net for all engines of a machine. It should help every machine with many games.

## Evening of 29 December: the end of the tune, about 15 cents
| Machine | games at once | million nodes/s (6 s searches side by side) | $ an hour, interruptible |
|---|---|---|---|
| 2 x Xeon E5-2690 v3 (24 cores, 2014), 128 GB, Alberta | 24 | 12.6; 12.5 with 36, 12.4 with 42 | 0.077 |
| Xeon E5-2696 v4 (22 cores, 2016), 64 GB, Norway | 22 | 10.1; 9.1 with 33, 8.5 with 38 | 0.069 |
| two 36-core machines of one host in Vietnam | – | never started: 10 minutes "Preparing GPUs", given up | about 2 cents lost |

One game a core is best here too. From order to first game: 3 to 5 minutes. `scripts/vast_cpu/cpurent.py` now measures the speed itself and puts it into the client.

## Graphics cards, for training
| Card | 1.1 net type, million positions/s | net with attack inputs | $ an hour, guaranteed | billion positions for a dollar |
|---|---|---|---|---|
| RTX 5090 | 5.64 (23 Dec) | 3.65 (28 Dec, held back by one thread of ours) | 0.43 to 0.50 | 47 / 26 to 31 |
| RTX 4090 | 3.45 (23 Dec) | – | 0.45 | 28 / – |
| **RTX 5080** | **3.38** | – | 0.22 | **55** / – |
| **RTX 5070 Ti** | **2.80** | **1.99** (card 82% busy, old six-core processor) | 0.17 | **59 / 42** |
| GTX 1080 Ti, at home | about 0.9 | 0.72 | power | |

- For a dollar the two smaller cards give more than a 5090, most of all with attack inputs. A full net of 109 billion positions would take about 15 hours on a 5070 Ti ($2.60) against 8 to 9 on a 5090 ($3.60 to $4.50).
- The threat figure of the 5070 Ti is one run of 60 seconds without a comparison of losses; the 1.1 net type was checked against our own card's losses and agreed.
- The trainer's busy main thread holds back every fast card. That work comes before the next rental.
