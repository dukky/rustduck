# Attacks through one blocker: how fast can they be (1 January 2027)

**Answer: not fast enough yet.** They cost +10.7 ± 0.7% time a node on AVX2 and about +10.8 ± 0.6% on Zen 5, 11 to 12 Elo, and won +9.2 [+3.4, +15.0] at equal nodes. This morning's form cost about 1 to 2 points more. Neither 64 columns nor leaving out the weak third brings them under the bar of +5%. Section 6.

Branch `xray-speed-0101`, from `pairs-xray-0101`. The input: `docs/xray-inputs.md`. 1% of time is taken as 1.1 Elo.

## 1. The floor, written before anything was made faster (13:40 UTC)

**What changes.** 60 positions from whole games, 30,000 nodes each (1 million updates; `bench 12` in brackets):

| An update | |
|---|---|
| sliders on the board | 5.1 (7.5) |
| of them, those that had or have a changed square on a ray up to the second piece | 2.7 (3.3) |
| triples that go, and come, for each side | 1.42 and 1.23 (2.5 and 2.2) |
| updates in which none does | 34% (14%) |
| rows that go and come in the same update (a slider or a target moved along its line) | 11% |
| rows whose mirror image goes or comes with them (both ends slide on the line) | 22% |
| rows added that are among the 1,024, 4,096 and 8,192 used most | 57%, 87%, 96% |

**What an update is.** 0.556 a node. Zen 5: 3,900 cycles with AVX-512, 4,800 without, so 1% is 39 and 48 cycles. Broadwell: 2,340 ns, so 1% is 23 ns or about 84 cycles.

**Where the time of the version this starts from goes** (Zen 5, parts switched off, rows of zeros; 95% ranges are 1.2 to 2 points, so only the large steps count):

| | AVX-512 | 256-bit kernels | instructions an update |
|---|---|---|---|
| all | 13.7% | 9.6% | 940 / 1,170 |
| lists made, nothing added | 10.5% | 6.2% | 690 / 710 |
| only the sets of squares copied and tested (512 bytes a position) | 4.3% | 3.9% | 160 / 175 |

So finding is three quarters of it, at 1.7 instructions a cycle, and the copy alone costs a cycle an instruction: it is memory.

**The least it can cost.** Assumed: no state of its own (the copy goes); each slider's eight rays as 64-bit lanes, a triple changed if a changed square lies on the ray up to its second piece: about 11 operations a board for four lanes with AVX2,
7 for eight with AVX-512, 12 for two on ARM; about 40 instructions to number a triple for both sides at once; 2.5 (Broadwell) to 3.5 instructions a cycle; 1 to 2 mispredicted branches, for the numbers of sliders and triples cannot be known; rows joined to the relations' own pass (an extra row: 16 to 20 cycles for 512 columns with AVX2, 8 to 10 with AVX-512);
waiting as measured between 512 and 64 columns on Broadwell (1.8 points) and from rows all in one place on Zen 5.

| Points of time | AVX2, Broadwell | AVX-512, Zen 5 | ARM (not measured, from instructions) |
|---|---|---|---|
| finding | 1.5 | 1.5 | 1.5 |
| numbering | 0.8 | 0.7 | 0.8 |
| adding, 512 columns | 1.2 | 1.2 | 1.7 |
| waiting, 512 columns | 2.2 | 2 | 1 |
| **All, 512 columns** | **5.7** | **5.4** | **5** |
| 128 columns | 4 | 3.5 | 3.3 |
| 64 columns | 3.2 | 3 | 2.8 |

These are estimates to about a point. At 1.1 Elo a percent the floor is 6 Elo with 512 columns, against +9.2 [+3.4, +15.0] at equal nodes.

## 2. Ideas, written down before the other attempts of the day were read

| Idea | Same values? | Guess |
|---|---|---|
| Nothing kept between positions; eight rays of a slider at once, compared with the squares that changed | yes | -4 to -6 points |
| A triple's number for both sides in one 64-bit sum | yes | -0.5 |
| Triples' rows at both ends of the relations' lists, no swapping | yes | -0.3 |
| Skip sliders that no changed square lies in line with | yes | 0 to -0.5 |
| AVX-512: all sliders in one pass, a mask for each | yes | -0.5 to -1 |
| Narrow rows added in the relations' first walk, not in a pass of their own | yes | -0.5 to -1 (narrow only) |
| Rows that go and come cancelled | yes | 0: finding them costs what it saves |
| One row where both ends slide on the line, in place of two that always come together | a net must be trained so, but it loses no knowledge | 11% fewer rows, -0.3 |
| Leave out the largest class, own piece behind own piece (37% of changes) | no | -1.5, if the loss allows |
| The king's pins from the search | yes | 0: 5% of the triples |
| Sums of 64 or 128 columns | no | -1.5 to -2.5 |

## 3. Learned on the way (useful for any input that is found again at each position)

- **Keep nothing per position that can be worked out from the two boards.** Copying 512 bytes into each new position and testing them took 160 instructions but 160 cycles on Zen 5 (4 points of time): both copies live beyond the first-level cache. Two boards, the squares that differ and a small table per square (4 KB in all) say the same.
- **Ask about all items the same way, without "did this one change?" branches.** Instructions are cheap (2 to 4 a cycle); a mispredicted branch costs 15 to 30 cycles, as it is only found out at the end of a long chain.
- **One loop with a hard-to-guess length is better than three.** Collect bits in one 64-bit mask, count them, then one loop over the set bits. With AVX-512 none at all: up to eight items are numbered at once whether there are any or not.
- **Both sides' row numbers in one 64-bit sum:** tables of (white's part, black's part in the high half), three lookups and additions, one multiplication for the square.
- **Loads of fresh stores:** a 32- or 64-byte load of something just written in smaller pieces waits for all of it. It cost 7% of the function's time in one place, where the compiler had joined two 8-byte loads into one of 16. Pass such values on in registers.
- **Lists for the common pass:** new kinds of rows go in front of the rows to subtract and behind the rows to add. No swapping, and no second pass.
- One comparison says "a second piece on the ray, and a change not behind it" (`Boards::rays` in `src/rel/xray.rs`).

## 4. What is expected on AVX2, before the measurement (barking, about 17:00 UTC)

Time a node over the engine without the input; game positions, two builds. The floor of section 1 is 5.7 points with 512 columns and 3.2 with 64.

| | Expected | Why |
|---|---|---|
| as it was this morning, 512 columns | +11.9 | measured on another server |
| now, 512 columns | +8.5 | finding and numbering 6.8 -> 4, rows 4.4 as before |
| now, without the weak third of the triples | +7 | a third less for the rows |
| as it was, 64 columns | +10 | measured |
| now, 64 columns | +6.5 | as with 512 |
| now, 64 columns, without the weak third | +5.7 | |
| pawn pairs on 64 columns with the facts of files | +4.5 | |
| with the triples beside them | 8 more, 6.5 without the weak third | |

## 5. The steps and what they gave (written at 15:45 UTC, before the measurements of section 6)

**The finding alone** (updates from 60 game positions in random order, desktop under load, counts of its clock, 30 are about 1% of time; repeats within 5%):

| | AVX-512 | 256-bit |
|---|---|---|
| this morning's form | 264 | 264 |
| now | 132 | 127 |
| of a slightly older form (138 and 152): which sliders are in line, their rays, numbers, requests for rows | 15, 44, 41, 40 | 16, 52, 53, 32 |

**Whole searches on Zen 5** (shared machine, other matches on the same cores, so +-1 point; an identical copy read between -0.9 and +1.2):

| | AVX-512 |
|---|---|
| this morning's form | +11.5 to +12.7% |
| n8: nothing kept, one comparison a ray | +10.3 to +10.9% |
| of it: rays 4.5, numbers 2.0, rows 4.2 | |
| n11, n13: loops not unrolled, fewer constants | +9.6 to +9.9% |
| last form (two plain loops in place of one) | section 6, where n13 reads higher too |

So whole searches gained 2 to 3 points where the finding alone gained 4: code, tables and rows have to come back from the second cache at each call, which the floor did not count. My floor of 5.4 was too low by what that costs; I have not put a number on it.

**What carries the gain** (`xray-s1`, rows set to zero, no training after; val-g13 and val-g19, loss as trained 0.018126 and 0.018724):

| Left out | Share of changed triples | Loss |
|---|---|---|
| all | 100% | +0.000346, +0.000398 |
| own piece behind own piece | 37% | +0.000069, +0.000092 |
| enemy piece behind own (discovered attack) | 29% | +0.000104, +0.000146 |
| own behind enemy (defence) | 8% | +0.000002, +0.000012 |
| enemy behind enemy | 26% | +0.000151, +0.000131 |
| **defence, and own behind own unless the blocker is a bishop, rook or queen (`--xray-lean`)** | **32%** | **+0.000038, +0.000067** |
| the slider's kind (rows averaged) | none | +0.000103, +0.000120 |
| all but the first 128, 64 columns of each half | none | +0.000111 and +0.000127; +0.000223 and +0.000246 |

Zeroing says what this net would lose, not what a net trained without them loses. `--xray-lean` is a hint and needs an arm.

**Next step, not started:** one 1/10 arm with `--xray --xray-lean` beside the net's other new inputs, about 3 h of card and 4,000 games at 100,000 nodes. Engine and both trainers' lists are ready; engine and CPU trainer agree on 2,000 positions (mean 0.25 centipawns, most 0.50). CUDA not run.

**Measurement ready:** `research/xray-speed/bark.sh`; results are read with `mq2.py --report main`.

## 6. The measurements, and the conclusion in Elo (evening)

Time a node over the engine without the input; rows of zeros, one tree, 60 game positions.

**AVX2** (`barking`, Broadwell, worker off, two builds of 55 passes each, an identical copy +0.5 ± 0.8):

| | Expected | Measured | Build A, B |
|---|---|---|---|
| this morning's form, 512 columns | +11.9 | +11.7 ± 0.8 | 12.4, 11.0 |
| **now, 512 columns** | +8.5 | **+10.7 ± 0.7** | 10.9, 10.5 |
| now, without the weak third | +7 | +8.9 ± 0.8 | 9.0, 8.9 |
| this morning's form, 64 columns | +10 | +9.5 ± 0.9 | 8.9, 10.2 |
| now, 64 columns | +6.5 | +9.1 ± 0.8 | 9.2, 9.0 |
| now, 64 columns, without the weak third | +5.7 | +8.4 ± 0.6 | 8.9, 7.9 |
| pawn pairs on 64 columns, facts of files | +4.5 | +6.8 ± 0.7 | 7.9, 5.6 |
| the same with the triples | +12.5 | +16.2 ± 0.8, so 9.4 more | 16.7, 15.8 |
| the same, without the weak third | +11 | +16.1 ± 0.6, so 9.4 more | 16.3, 16.0 |

**A fault of mine:** 22 engines at once did not fit in the 8 GB of that server. The kernel ran out of memory, and the second of the two measuring processes died in both builds. The figures are those of the first, taken with memory nearly full. This morning's form reads as on another server (+11.9), so I trust the order of size; differences under a point are not settled.

**AVX-512** (Zen 5 desktop, matches on the same cores, 105 passes, an identical copy +0.6 ± 0.8): the last form +10.8 ± 0.6, n13 +11.3 ± 0.8 (+9.6 earlier in the day), the last form without any AVX-512 code of its own +10.0 ± 0.9. So that code earns nothing that can be seen and can go. 64 columns and the lean form were not measured there in the last form; an older lean form showed no gain (10.6 against 10.9).

**In Elo,** 1.1 a percent. The range is that of the 4,004 games; the shares kept are guesses from small nets (a quarter of the columns kept 71% for pawn pairs, a third 82 to 85% for other inputs) and from rows set to zero (83 to 89%).

| | Gain at equal nodes | Time, AVX2 | Left, AVX2 | Left, Zen 5 |
|---|---|---|---|---|
| 512 columns | +9.2 [+3.4, +15.0] | -11.8 | **-2.6 [-8.4, +3.2]** | -2.7 [-8.5, +3.1] |
| without the weak third | about +8 | -9.8 | about -2 | not measured |
| 64 columns | +6.5 to +7.8 | -10.0 | -2 to -3.5 | not measured |
| 64 columns, without the weak third | +5.5 to +7 | -9.2 | -2 to -4 | not measured |
| at the floor, 512 columns | +9.2 | -6.3 | +2.9 | +3.3 |

- **The bar is missed:** +5% at most on both, or a clearly positive sum.
- **The floor is not reached, and I now doubt it.** Finding the triples takes half the time when timed alone (4 points), of which whole searches show about 1. The floor counted instructions, not what the extra code, tables and rows cost the rest of the search. Narrow columns gained less than expected for the same reason: on AVX2 finding costs much more than adding.
- Gain beside the pawn inputs is unknown; the price there is no lower.

**The net without the weak third (3 card-hours): no place after the three cheap inputs.** It saves 1.8 points alone, but nothing that can be seen beside the pawn inputs, where it would be trained.

**Take it up again** if three men on a line, first in the discovery agent's sieve, show clearly more than +12 Elo at equal nodes beside the pawn inputs, or if the general pair engine finds such triples in a pass it makes anyway. What is not explained: three points between the finding alone and whole searches. Counters for cache misses on a quiet Zen 5 would be the next look.
