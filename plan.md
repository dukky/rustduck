# Rustduck roadmap

Last updated: 2026-12-27 23:00 UTC (short version, written from main `8140446c`)

Where the project is going, what runs now, what the owner decided, and what comes next. Rules for working are in
[`docs/standing-rules.md`](docs/standing-rules.md), testing and merging in [`docs/development.md`](docs/development.md).

- **Archive:** the long plan up to 27 December is kept unchanged in [`docs/archive/plan-full-2026-12-27.md`](docs/archive/plan-full-2026-12-27.md).
  **A97 means line 97 of that file.** (Its relative links are written for the repository root.) Read the line before acting on a row here.
- **Closed ideas** with results and reopen conditions: [`docs/closed-ideas.md`](docs/closed-ideas.md). Before building anything: `python3 scripts/tried.py <words>`.
- **Upkeep:** one place per fact. A finished row is removed here in the same commit that puts its result into `docs/closed-ideas.md` or a docs file.
  Every postponed item keeps its trigger. No dated diary sections.
- Intervals are 95%. "10+0.1" is seconds plus increment; "at 100k nodes" is a fixed budget a move. OB = OpenBench test number.

## 1. Goal and where we stand

**Goal:** top 10 of the CCRL Blitz single-CPU list (tenth place 3759 on 25 Dec 2026, rising about 5 a month; first place 3793).
Further out: the CCRL 4- and 8-CPU lists, beating Stockfish 17, and ideas that could reach first place ([note](docs/agent-army-priorities-2026-12-22.md)).

| | |
|---|---|
| Strength | **3716.0 [3710.1, 3722.0]** for Rustduck 1.1 (`ddd1b1a1`), self-tested on the CCRL Blitz scale, not an official CCRL rating; 3,000 games, 15 anchors, 120+1, 27 Dec |
| Released | [1.1](https://github.com/dukky/rustduck/releases/tag/v1.1) on 27 Dec, +89.2 [+81.1, +97.4] on 1.0 in self-play at 60+0.6; 1.0 on 13 Dec (3690) |
| Main | plays like 1.1 (bench 146525) plus one speedup (`b3c5eae7`) and the fixes for tablebase scores late in the fifty-move count and for `isready` right after `go` |
| Net | `kb64a-both` (24 Dec): 64 blocks (king squares by five bands of the material faced, split by a faced queen), 1536 x 2, 16-wide first layer, no linear output, 8 output buckets |
| Data | 21.2B positions, 43% own self-play at 5,000 nodes, 57% Lc0 test80 of 2024; a full run reads each about 5.8 times |
| Search | alpha-beta with the usual parts, tuned jointly on 24 and 26 Dec. What each part is worth: A66 |
| Clover 9.1 | **−4.8 [−15.6, +6.0]** at 60+0.6, 256 MB, 26 Dec (−29.7 on 23 Dec). At 10+0.1: −16.1 on 23 Dec, not repeated since |
| IronRook 1.3.0 | +27.9 [+18.0, +37.8] at 10+0.1, +25.6 [+14.9, +36.4] at 60+0.6, 27 Dec |
| Stockfish 19 | one thread each, 20+0.2: −98 [−114, −83], 400 games, 25 Dec |
| Eight threads | 3749 ±15 on the CCRL Blitz 8CPU scale (self-tested, 360 games); 7.5x the nodes but the same depth only 2.2x sooner |

**Chance of the top 10 (a guess, 26 Dec):** 10% by the end of March 2027, 40% by the end of 2027. It needs about 150 Elo of self-play gain (A92).

## 2. Running now

| Item | Where | State | What it decides |
|---|---|---|---|
| **Relation inputs (which piece attacks which), width 256 or 512** | OpenBench 181 and 184, 60+0.6 | 512 against the control: +79.9 at 100k nodes, **+25.5 [+19.7, +31.3]** at 10+0.1. New, read from OpenBench on 27 Dec and not in the old plan: 256 against the control +71.7 [+65.6, +77.9] at 100k nodes (OB 182); **256 against 512 directly −2.6 [−8.2, +3.0]** at 10+0.1 (OB 183) | the shape of the next full-size net: section 4, step 1 |
| Weights kept within 8 bits (`rel256c`, `rel512c`) | 1080 Ti, night to 28 Dec | time per node of `rel512` would fall from 1.48x to 1.39x (AVX-512), 1.64x to 1.52x (AVX2) | judged on its own, apart from the width |
| Engine for either width (`threat-engine-1228`) | agent | rows in a second file | needed before the full-size run |
| Leela BT4 labels on our Leela positions, one 1/10 net | 1080 Ti, tonight | offline check negative, no gain expected (A94) | 4,000 games at 100k nodes against `a-s1`; never merged without the owner |
| Rescoring our data with our own engine | offline study, then one 1/10 net | half of the label becomes a blend with today's net alone (A93) | 4,000 games against `a-s1`; not run if the study finds the blend clearly worse. The larger teacher net (A95) is decided after it |
| One set of search rules for CPU and GPU (`shared-rules-1227`; `gpu-compiler` in engine-learning) | agents | trial: same tree, +0.2% cycles [−0.4, +0.9], 99% of the hand-written GPU speed (A78) | no merge before every mark holds: staged form, endgame tables and off-by-default options in the rules, engine tests, timing on several quiet CPUs, and the [review list](docs/gpu-search-review-2026-12-27.md) |
| Matches against Stockfish 19, Triumviratus 9.0, Gaia 4.5.2, Incipit 0.7.0 | GitHub, started 27 Dec 22:37 UTC | each at 25,000 and 500,000 nodes, 10+0.1 and 60+0.6 | where stronger engines gain on us |

### Resources now

| Machine | Doing | Next |
|---|---|---|
| GitHub Actions | the 16 matches above; merge queue empty | gates and ladders come first |
| OpenBench (rented servers, desktop) | relation inputs at 60+0.6 | games of the 8-bit, BT4 and rescoring nets |
| Desktop GTX 1080 Ti | small nets above | the parts of the full-size run that are not rented |
| Rented GPU | nothing; about $2.40 of credit left | main stage of the next full-size net, on the owner's yes |
| Laptop | the owner's; no measurements unless offered | – |

## 3. Owner decisions that still bind

Those already written in `docs/standing-rules.md` or `docs/development.md` (data sources, other engines' code, code review, labels for public numbers, queue rules) are not repeated.

| Date | Decision | A |
|---|---|---|
| 27 Dec | Relation inputs: 256 and 512 columns play each other directly at 10+0.1 and 60+0.6; the 8-bit limit is judged on its own; a second seed if it is close | 97 |
| 27 Dec | The full-size run needs the owner's yes and stays within the credit already there | 97 |
| 27 Dec | Leela BT4 labels may be tried; they **stay out of main and of releases** until the owner says otherwise | 94 |
| 27 Dec | The shared search rules may be built; nothing is merged before all marks hold | 78 |
| 26 Dec | Existing training data is never overwritten: rescoring always makes a copy | 93 |
| 26 Dec | What the owner hopes for most is a genuinely new idea | 98 |
| 26 Dec | More data and more diverse sources are of interest; the hold on other engines' published data (22 Dec) stays until the owner lifts it; more Lc0 test80 months are allowed | 102, 394 |
| 24 Dec | Several full-size nets from one shared main stage: liked, for later; rental only on the owner's go | 126 |
| 23 Dec | **Direction:** (1) nets on rented GPUs when the owner says, aiming at $1-2 a net; (2) one tune per new net; (3) speed through the net's shape; (4) in search almost only big ideas, +4 or more in long games, no small single-rule screens; (5) settle whether we fade in long games. MCTS and GPU search are side projects | 64 |
| 23 Dec | If a new net gives under +3 at 60+0.6, the tune comes before further nets | 64 |
| 23 Dec | MCTS work is paused. It is to be strong as its own engine, perhaps with a little help from Rustduck's net; no design in which Rustduck picks the move (22 Dec) | 167, 204 |
| | MCTS at the pause: 3295 [3267, 3325] with one thread, 3369 [3336, 3404] with four (self-tested, CCRL Blitz scale); restart notes are private; its `Hash` option is not cleared for timed play | 167-169 |
| 23 Dec | The proposal to split time 65/25/10 between candidates, one research experiment and prototypes is **not** adopted | 41 |
| 22 Dec | Correctness fixes: merge what is free; understand the cost of the rest before merging it | 718 |
| 22 Dec | OpenBench screens search candidates, GitHub keeps the merge gates: trial to 29 Dec ([rules](docs/openbench-lane-trial.md)) | 722 |
| 21 Dec | Hash 256 in every test and ladder | 529 |
| 21 Dec | Nets are the main line while they pay; search takes about a quarter of the test games and is nominated on timed games only | 744 |
| 21 Dec | Results logged on 21 Dec between about 03:00 and 15:30 UTC count as unverified until checked again | 758 |
| 21 Dec | Plan edits are committed straight to main | 769 |
| 20 Dec | New inputs: make them fast first, so the first test does not fail on speed. (Done for relation inputs) | 1071 |
| 18 Dec | Learned search control and tiny nets in search wait for 1.1, the net recipe and the data tests | 1168 |
| 18 Dec | Net files are stored in 8 bits; they move to release assets when they outgrow GitHub's 100 MB; no zstd dependency | 944 |
| 18 Dec | Download names `-avx2` and `-compat`; change `release.yml` and the dashboard together | 1268 |
| 17 Dec | Before any long GPU run with a new shape, profile the trainer | 936 |
| 17 Dec | Fast verdicts: tunes start as short probes | 948 |
| 11 Dec | One edge of our own rather than sheer amounts of data | 1339 |
| 7 Dec | A better recipe before bigger nets | 1340 |

**Rule used for 1.1, kept as the pattern for a rating that decides a release (21 Dec, A742; [submission guide](docs/ccrl-submission.md)):** choose build, games and pass
line beforehand, one run per build, publish the result whatever it is. The pass line for the next release is not set (section 8).

**Waiting for the owner**
- Yes or no to the full-size relation net (rental), once the 60+0.6 games are in.
- Lift the hold on other engines' data (IronRook 23.4B, Incipit 78.2B positions, CC BY 4.0)?
- A short last training stage nearer to game results, and the other tests in [data practice](docs/data-practice-2026-12-27.md).
- Protect `main` on GitHub. Remove the finished rental: is the machine gone, what did it cost, remove its OpenBench login, delete the uploaded training data (A151).
- Post the write-up about the GPU search (A139). Submissions: CEGT, Graham Banks, Ipman's list; TCEC, after asking whether Lc0 data is accepted; ICGA, check it still runs (A1242, A1245).
- Old data that could be deleted: about 66 GB on E, 30 GB on the desktop, 16 GB on D (A750). Health check of the E drive.
- When to drop the old dashboard address; the bot's old app name on the server (A1226). If GitHub's front page still shows the unrelated contributor: ask GitHub Support (due since 23 Dec, A1224).
- `cpu-head-gemm` (trainer for CPUs, 5 to 7 times faster, exact): merge or leave (A1345).

## 4. Next, in order

1. **Full-size net with relation inputs.** When OB 181 and 184 are in: choose the width; if it is close, train a second seed first. Then check loss on val-g13, val-g19 and
   T80 March, engine against trainer, and time per node on AVX2 and AVX-512 ([checks](docs/threat-net-review-2026-12-27.md)). Then the owner's yes; part of the main stage on a rented RTX 5090, the rest on the 1080 Ti.
   Keep the data mix as it is (five mixes tested, none better, A88), WDL-skip 4 and the low-rate last stage (+4.0 [−0.1, +8.1], A96). **Keep `main.e32.bin`** for later sibling nets (A126).
   Speed is what decides: relations cost 1.5 to 1.77 times the time per node on other machines.
2. **When that net is trained:** gate it at `stc` (new shape), measure it at 60+0.6, 256 MB. Under +3 there: the tune goes before further nets.
3. **One tune on the new net:** 2 parts CPU and 1 part GPU worked on 26 Dec. The GPU tuner repairs large errors, small gains are unproven, so a timed match decides (A79). Take the list in section 6.
4. **Tune of the last layer on game results** after the next big net, about 3 hours on three servers (method works, today's net gained nothing, A105).
5. **A fresh list of new ideas, each with a ceiling test first,** when the next big net is judged (1.1, the other half of the trigger, is out). Start from this:
   no good quiet move lost to reductions or pruning would be worth +94 [+79, +110], most of it in few, large misses visible only deep down (A98).
6. **By expected value after relation inputs** (A92): better labels, speed, longer training.
7. **Level of 1.1 on balanced openings:** 1.1 against 1.0 on the ladder's book, 1,000 games at 60+0.6, +15 to +20 predicted (A92). The game figures against 1.0 so far use the unbalanced UHO book.

**Stop doing (26 Dec, A92):** search screens worth under +4, more reshuffling of the same data, a ladder after every merge.

## 5. Triggers

### Already fired: pick up or close

| Item | Trigger that has fired | First step | A |
|---|---|---|---|
| Clover at equal nodes and at 10+0.1 | after every net merge and strength merge; last played 23 Dec, −2 [−19, +14] at 100k nodes | 100k and 500k nodes, then 10+0.1, on main; also settles whether we fade | 1390, 176 |
| Learned search control, tiny nets in search | after 1.1, net recipe and data tests | owner decides; ranked list and limits in A1107-1166; label gates have passed before without any Elo | 1083 |
| Predict where another ply pays (root and main line) | after 1.1 | compare with a simple rule from score gap, stability and node share, equal budget | 50 |
| Low-clock time management of the Lichess bot | after the release (10 Dec) | cap only real overspends; the blunt version cost strength | 1402 |
| Loss-based choice of training data: games | after the release | selected arms were 1% worse on loss, so low value | 1400 |
| Hold on other engines' data | the unique-data games (OB 42) are in: a third of the data −19.5 | see the owner's list above | 394 |
| Which mode for correctness fixes | before the next `nonreg`: five fixes used the short one although `development.md` says `ltc-nonreg` | reconcile the rule | 1377 |
| OpenBench trial | ends 29 Dec | keep, change or drop; also whether reviewers' pass ratings ranked the results | 722 |

### When X, do Y

| When | Do | A |
|---|---|---|
| a 1/10-scale net passes its line | second seed with its own control, then games; full size only on the owner's word | 385 |
| any net changes | refit the neuron order (`netloop.py` does it when embedding), re-measure `LABEL_SCALE_1024`, refresh the head fixture, all in the net's commit | 687, 1296 |
| a new net shape gets its first full run | keep the main-stage checkpoint for sibling nets (about 13 h a version on the 1080 Ti) | 126 |
| relation rows go into the export | check layout and sizes of the packed file | 1380 |
| the next big net is played | repeat the GPU tune of the last layer | 105 |
| a relation net matches its trainer | test whether the GPU engine can afford it; it needs a new step there | 77 |
| a relation net wins timed games | ask whether better evaluation allows cheaper search ([follow-ups](docs/gpu-search-review-2026-12-27.md)) | 78 |
| the relation net is judged | pawn-structure inputs may come next | 97 |
| the ladder's anchors are changed anyway | swap Koivisto 6.0 (3487) and Reckless 0.7 (3491) for two at 3750 to 3800, with one overlap ladder on both sets | 99, 972 |
| the next CPU speed pass | keep capture keys instead of computing them twice; first split accumulator updates, refreshes and activation on boards with much material ([one-CPU study](docs/one-cpu-2026-12-26.md)) | 1378, 16 |
| before the next release | `build-pgo.sh` must train both settings of `RUSTDUCK_FEWER_LINES`; standalone Linux files without glibc; time main on Apple silicon (speed round 9 was not); full `info` lines (whole main line, `seldepth`, `hashfull`, running `nps`), promised since 1.0 and still a listed limitation of 1.1 | 109, 80, 1225 |
| a many-core event (TCEC, CCC) is in sight | helper threads allocate before the clock starts (32 threads lose 1.3 to 1.8 s); one copy of the net per memory region, which needs a rented two-socket machine (owner) | 150, 155 |
| the 4- or 8-CPU lists matter | tune 4 threads; resume the paused match of three ideas against repeated work (+0.7 [−13.7, +15.1] after 472 of 1,000 games) | 75, 1395 |
| CPU servers stand idle | new own self-play is the useful filler; candidates in A102 (a) to (c) are tested first with a small net at about 6 passes over a small pool | 102 |
| someone wants to buy CPU time for self-play data | only after a test shows that fresh own data pays; estimate of 19 Dec: about £6 to 8 per billion positions on AWS spot, first a 15-minute speed run | 1296 |
| GitHub datagen is to be switched on again | check generator headers and the data test, dispatch only when the lane is on, count finished files: a failed dispatch advances the seed counter | 1384 |
| an SPRT result splits speed and strength | run `scripts/sprt_by_cpu.py`; first use on the 19 Dec net: all classes agreed ([trial](docs/development.md)) | 1283 |
| GPU is the bottleneck for nets, or a second net lane is wanted | nets trained on the CPU (H512 about 22 min per billion positions) | 1341-1345 |
| CI is idle and nothing better waits | `lmr-protect-linear-r2` at long time control | 1393 |
| someone wants multi-machine jobs beyond OpenBench | the registry and job runner of 20 Dec, paused; OpenBench covers most of it | 1069 |
| **by 31 January 2027** | 166 raw November data files (57 GB) expire on GitHub and are not in the 24 Dec archive: check for another copy or save them | 151 |

### Open housekeeping (no trigger, nobody has it)

- One permanent results file; unit tests on Windows, Mac and ARM; a sanitizer run; credits for the piece-square tables of the hand-written evaluation and for the MCTS exploration rule (A151).
- Data registry: one file with every seed, engine, nodes, scale and place (A1296). Unused own data of generation 15: 609M positions, `D2080`-`D2084`, `D2100`-`D2101`.
- Before new data or trainer work: check that no held-out file is in a training list ([validation sets](docs/nnue-experiments.md)), atomic saves and resume; no `shuffle --consume` until written files are verified (A1199).
  Two label scales exist in stored server data: 252M positions unscaled, 23M marked `-ls910`; never mix them unscaled (A885). E holds some of these files.
- Test pipeline (audit of 13 Dec, A1188): require complete shards and a minimum number of pairs before a verdict; check openings for overlap; check that `LmpHistMul16` changes decisions before it is tuned.
- The server lent to agents goes back to OpenBench; lower the 800 Mbit/s floor for rentals to 400 (A151).
- `netloop.py` takes one validation file; it should report val-g19 and T80 March (A928).
- The CUDA trainer gives NaN at 256 wide with a 32-wide first layer, a shape we do not train (A726).
- An `info string` when the `compat` build runs on an AVX2 CPU, where it is about 10% slower; SSE kernels for older CPUs, which today run 12.7 times slower (A1281).
- Local `gauntlet.py`: colour, adjudication and concurrency faults from the 13 Dec audit are open (A1201); it is for sanity checks only.
- Findings that might be published, each to be checked first: the scale method for small nets, the speed of our trainer, 4-step 8-bit weights, negative results (A1246).

## 6. Lists that wait for one event

**For the next tune** (none was in the three tunes of 24 to 26 Dec; check this list when parameters are chosen): one ply less where the table entry is five plies too shallow
(`deep-stale-iir-1223`, +2.1 ±3.8), less reduction at main-line nodes, history for winning captures, stronger reductions on the opponent's moves (OB 82 hints at it),
two plies of singular extension on the main line, `Rule50Div`, the four adaptive-reduction values of `ideas-e1-continue-adaptlmr`, `FutilityMaxDepth` (A70, 67, 100, 104, 728, 938, 1394).
Before a joint tune: play all values scaled together by 0.85 and 1.15; if neither side wins, do not spend the games (A1290).

**Events that reopen a closed idea** (the rest: a stated new reason; full list with results in [`docs/closed-ideas.md`](docs/closed-ideas.md))

| Event | Idea |
|---|---|
| a new net is embedded | last-layer tune, GPU tune, joint tune, lazy-evaluation margins |
| a signal the main net and today's inputs do not carry | adaptive reductions, learned filters, cheap margins, uncertainty of the evaluation |
| a forecast that finds 60% of large misses at 5% more nodes | the second big search bet |
| a card many times faster than the 1080 Ti | GPU helping a single game |
| a cheaper lookup, or cheap 1/10 runs | pawn-structure inputs |
| about 1B fresh positions of our own | the test of new against old self-play data |
| a trainer that matches the size of the updates | weight sharing across king squares and bands |
| nets trained with overlapping bands | delayed or frozen material bands |
| four or more engines on one test machine | one shared copy of the net |

**Untested ideas with some evidence** (none is scheduled; each needs a stated reason and a ceiling test):

| Idea | What speaks for it | A |
|---|---|---|
| Forecasting which reduced quiets are large misses (50 cp or more) | worth +46 if free; needs 60% caught at 5% more nodes before any games | 86 |
| Deep-search labels (5M positions at 100k nodes, about 185 core-hours) | first of six research bets; but 20k-node labels hardly helped and look-ahead labels failed | 34, 46 |
| A small block applied twice at the root, or a net that refines itself | published only | 55, 39 |
| Proof-number mate search (`go mate N` first) | never built; the ceiling is probably small | 38, 990 |
| Correction history or margins by material band | cheap; the pair version lost −7.1 | 1077 |
| First correction history keyed on threatened pieces, ranks 4 to 14 of the [wiki comparison](docs/cpw-comparison-2026-12-22.md) | the first threat-keyed version failed | 170 |
| Drawn piece endings we overrate | once +2.5 up against Clover we still draw 50 of 335 games, Clover 21 of 480 | 67 |
| Evaluation or search on full boards | the whole Clover gap of 24 Dec arose with 46 or more of 62 points of material on the board; cause unknown | 122 |
| MTD(f) driver, enhanced transposition cutoffs | one-afternoon tests, kept only from +1% at short time control | 991 |
| Opponent's clock: prefer complicated moves when they are short of time; opponent modelling after that | the clock rule itself gave +5.5; effect mostly without increment | 1133-1160 |
| Late move pruning by measured chance (RankCut) conditioned on state | blunt versions lost 16 | 1290 |
| Fewer games: Gaussian-process tuner, outcome model, trees on lost positions | process ideas of 12 Dec, not started | 1319-1329 |
| Smaller hot code, no linear output with other widths, first-layer products in 16 bits on AVX2 | speed, 1 to 2% each at most | 109, 669 |
| Net shape: deeper or more heads after the transformer, two activations, pawn-pair features, wider than 1536; a loss that orders near-equal positions | open; time each shape on the CPU first | 981, 1078, 1080, 1340 |
| Self-play from the book's openings, filtering, result weight that changes with the phase | only with a stated data hypothesis | 980, 981 |

## 7. Working knowledge

**Numbers in use**

| What | Value | A |
|---|---|---|
| Self-play Elo to rating points | about 0.3 (0.1 to 0.5); 15 releases of seven engines 0.35 [0.30, 0.40] | 92, 96 |
| Doubling of nodes or speed | about 76 Elo near 100k nodes; +10% speed about +7 to +10 at short time control; 1% more nodes 2.2 Elo at 5,000 nodes only | 135, 937 |
| Net gain on the clock against fixed nodes | 0.7x [0.4, 1.2]; read a net at 8,000 timed games | 68 |
| Loss to Elo (shape, length, amount of data) | 0.00001 val-g19 is 0.78 Elo [0.67, 0.92], scatter 3.8; use the mean with T80 March. For data mixes and labels loss predicts poorly, games decide | 174 |
| Seed gap at 1/10 scale | about 0.00003 loss; games ±6 at 4,000 games | 357 |
| Full size against 1/10 | +33.4 [+27.3, +39.6]; 1/10 gives the direction, overstates size; 1/30 only for shapes | 127, 371 |
| The net of 20 Dec against the net of 1.0, same search | new, read from OpenBench: +21.0 [+14.9, +27.2] at 100k nodes, +13.7 [+5.9, +21.6] at 1M, +11.5 [+5.6, +17.4] at 10+0.1 (OB 88, 89, 87) | 127 |
| Chance that our two test stages pass a true +2 / +3 | 8% / 23% | 64 |
| Cost of one long-game Elo | search 1,500 to 2,500 core-hours, nets 15 to 25 before GPU time | 64 |
| Training speed at full size | RTX 5090 5.5M, RTX 4090 3.3M, GTX 1080 Ti about 1M positions a second; main stage 68.3 of 109B positions, about 3.8 h on a 5090, 21 h on the 1080 Ti | 126, 161, 614 |
| OpenBench against GitHub | about a third of the games an hour | 624 |
| Share of time in the net | 49% Zen 5, 55% Ice Lake, 66% Broadwell; refreshes 10 to 14%, of which king bucket 66%, material band 22%, mirroring 10% | 91 |
| Most blocks the trainer can hold | 64 (feature numbers are 16 bits) | 957 |

**Rules learned from failures**
- Fix the pass rule before the first game. Words: *rejected* (a sensitive test was clearly negative), *parked* (next step not worth its cost), *unresolved* (confounded, or the check failed its own control) (A335).
- Fixed-node wins often vanish on the clock: they never nominate a search change. Nor do node counts to a depth, counts of changed moves, counts of wrong prunes, single-decision replays or move agreement (A108, 288, 694, 703, 1291).
  Ideas that save nodes need a control that cuts the same share at random (A277).
- **Default bench equal does not mean same play** when a rule acts only deep down or on an option (`deep-stale-iir-1223`, `spsa-1226-deep`): never the speedup lane (A70, 106).
- Options under test must be listed by a plain build, or the match runner drops them silently (A128).
- Timing: a byte-identical copy of main runs as a candidate and must read zero; a fresh file copy each time (one file can be off by 1%); AVX2 and AVX-512; also a server under load; subtract start-up; judge a net's speed with its own weights (A90, 124, 149, 510, 712). The corrected tool is on `speed-pairs-tool`, not yet reviewed.
  Profile-guided builds, which we release, gain less than plain ones. Judge net shapes on AVX2 hardware too (A1053).
- Tunes: `combine=sum` with a full schedule (`spsa.py check` enforces it); a good tuning score is not a result (Q 3.10, then −9.5 in games) (A106, 917).
- Nets: compare arms at equal samples (A265); fit probes on training games only, val-current is for scoring (A320); older trainer binaries reject today's files, rebuild them (A141).
- GPU matches: at equal nodes good for sorting net shapes; at 1,000 nodes never for data or search rules, at 25,000 nodes 6 of 8 recipe results agree with the CPU (A79, 140).
  Fixed-node play uses the "settled" limit, tunes a hard limit or node clock (A112). Ending won games early is safe at 25,000 nodes, not at 5,000 or with different limits per side (A77). Its test data never enters training (A139).
- Blind reviewers rank candidates well (AUC 0.78 [0.64, 0.90]) but give no verdict (A622).

## 8. Known problems and open questions

- The scale of our rating: the ladder read 20 to 30 above another list's mapping on 16 Dec, but Clover in our seat fitted within +8 of its CCRL rating (A952, A970).
- We may fade slightly with more time (about 9.5 ±10 lost from 10+0.1 to 60+0.6 against Clover): likely, not shown (A132). The current engine has played only 60+0.6.
- Fixed-node results before 17 Dec count nodes twice at the step into quiescence; do not compare them with later ones (A1352). Ladders before 25 Dec: real error ±6.6 where ±5.6 was printed (A113). Ladders before 21 Dec: 64 MB of hash.
- Time control 40/15 (CCRL) is untested (A1353). Threads are not tuned at 4 or more.
- Six-piece tablebases are too large for GitHub; the ladder uses 3-4-5 (A953).
- Small real faults left alone: the ProbCut veto ignores the bound type, table entries never get their age refreshed, null move hides some mates by zugzwang: one correctness bundle, about 0 Elo (`probcut-bound-1223`) (A67).
  Doubtful rules counted and left: the bound stored after pruned moves, razoring, repetition across a null move (A116).
- Branches from before 20 December carry the old history (two commits with a stranger's address): rebase before pushing one; old and new commit numbers are in `docs/sha-map-2026-12-20.md` (A1224).
- Desktop: keep 20 GB free on `/`; the E drive dropped out twice, nothing irreplaceable only there; our own self-play cannot be made again, its backup is on D (A750, 756, 1356).
- Bot merges skip `ci.yml`; the queue runs the same checks itself (A1355).

**Questions this rewrite could not settle** (contradictions found; the owner or coordinator decides)
1. Correctness fixes: `ltc-nonreg` (rule) or `nonreg` (practice in five merges)?
2. Search changes: straight to the long gate (26 Nov), short merge plus long check (6 Dec), OpenBench screen then long gate (22 Dec), or OpenBench as the gate (one case, 23 Dec)?
3. Anchors: "replace before about 3720" (A1351; we are at 3716) or "not urgent" (A99)?
4. Pass line for the next release: none is set. "+20 over the last release and a lower bound of 3700" was for 1.1.
5. Where do self-play data and searched positions stand: "own datagen is no longer the main source" (standing rules) or "more self-play when servers idle" (data practice, A102)?

## 9. Where to find everything

| Topic | Place |
|---|---|
| Owner's rules / tests and merging / OpenBench trial | `docs/standing-rules.md`, `docs/development.md`, `docs/openbench-lane-trial.md` |
| Closed ideas, all results | `docs/closed-ideas.md`; `scripts/tried.py`; `tests/*.jsonl`; branch `queue-state`; [OpenBench](https://openbench.duk.im) |
| Which old "closed" claims are weak | [claims audit, 22 Dec](docs/claims-audit-2026-12-22.md): check it before relying on an older claim |
| Live state | dashboard https://rustduck-dash.dev.duk.im |
| Nets, validation sets, naming | `docs/nnue-experiments.md`, `docs/nnue.md`, `net/chain.json`; data formats `docs/data-format.md` |
| Relation inputs | [review](docs/threat-net-review-2026-12-27.md); `docs/net-inputs-1226.md` on branch `net-inputs-1226` |
| Data: what others do, what to test | [data practice](docs/data-practice-2026-12-27.md) |
| Search: audits and roadmap | `docs/search-audit-2026-12-17.md`, `docs/search-roadmap-2026-12-21.md`, `docs/history-scale-audit-2026-12-17.md`, `docs/cpw-comparison-2026-12-22.md` |
| Audit of 26 Dec, one-CPU profile | `docs/codex-audit-2026-12-26.md`, `docs/one-cpu-2026-12-26.md` |
| Research bets | [22 Dec note](docs/agent-army-priorities-2026-12-22.md), `docs/research-2026-12-16-cpu-options.md`, `docs/research-2026-12-16-cross-game-cpu.md`; a private catalogue of 79 ideas, 34 never tried (21 Dec, A612) |
| GPU engine, compiler, MCTS | repository `dukky/engine-learning` (branches `gpu-warp`, `gpu-compiler`, `gpu-search-speed`); [review](docs/gpu-search-review-2026-12-27.md) |
| Releases, CCRL, other lists | `docs/cci-analysis-2026-12-16.md` (1.0 on the CCI list), `docs/ccrl-submission.md`, `docs/releases.json`, `docs/release-notes-1.1.md` |
| Provenance and credits | `docs/provenance-review.md`, `CREDITS.md` |
| Older logs | `docs/archive/plan-full-2026-12-27.md`, `plan-log-2026-12-20.md`, `plan-log-2026-12-15.md`, `plan-log-2026-12-12.md` |
