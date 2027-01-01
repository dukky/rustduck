# Can one reply, or one threat, answer a whole family of moves? (31 December 2026)

Bet 2 of [the search note](search-and-next-leap-2026-12-31.md). Rules below were written before any number was seen.

## Rules fixed beforehand

**Positions.** 400 from our own games, one a game and none sharing an opening line in both halves; fresh hash table and histories for each; every completed iteration to depth 14 (or 3 million nodes) is logged. All nodes count, static cuts included. Intervals: 95%, bootstrap by position. The logging must not change the search (same node count with it off).

**Part A, replay of a known sequence.** At a node N some moves have been tried and refuted. Every reply that cut in their subtrees is remembered under N, by the line that led to it, with the latest replies as a default for a defence not seen before. Before the next move's null-window search the opponent gets a *scripted* search of the same depth: he may only play remembered replies; the defender may play everything; leaves are fresh evaluations. If the script refutes the move and the real search does too, all the real search's nodes are "covered". A covered subtree is counted once. Variants, each alone on the same trees:

| variant | the opponent may play |
|---|---|
| `known` | hash move, killers, countermove (the rival: what the engine has already) |
| `first` | the first reply of the earlier siblings, then as `known` |
| `seq` | the remembered sequence |
| `seq+known` | both |
| `wrong` | the sequence of an unrelated node (control: must be clearly below `seq`) |
| `self` | the sequence of the very search just made, no hash scores (planted: must cover at least 90% of refuted moves, else the instrument is broken) |

Go on only if at the greatest depth: `seq+known` covers at least 25% of all nodes free of charge (lower end), **and** at least 10 points more than `known`, with under 2% false refutations. "Paid" (covered nodes less those the scripts cost) is reported: it must be above 5% to be an engine idea and not only a bound.

**Part B, a threat and its zone.** At a null-window node of depth 3 or more, out of check, a free null-move search asks what the opponent does if we pass. If passing fails low, the threat's zone is: `z1` the squares of the first reply (from, to, between); `zl` those of the whole main line; `zt` those of every reply in the proof. A quiet move is *off* the zone if it neither starts nor lands on it, attacks no square of it newly (its own or by an opened line), and gives no check. Counted for each rule: nodes under off-zone moves that did fail (perfect use, nested ones once), and good moves (score above alpha) that the rule would have thrown away.
Rivals with the same share of moves: a coin; the move's rank; the null score alone, without a zone. Planted: a zone that knows the good moves in 9 cases of 10 must show a far lower risk.

Go on to games only if at the greatest depth a rule's perfect use saves at least 25% of nodes (lower end), **and** off-zone moves turn out good at most half as often as on-zone moves of the same depth, rank and null score. A leap further needs the saving to grow with depth: at least 5 points from depth 10 to depth 14.

**Games, if reached.** Equal charged nodes, null search free, off-zone moves skipped; against main and against skipping as many moves by rank. Bar: +40 over main (lower end above +20), and +25 over the rank control.

**Change to part B after a first run of 12 positions to depth 11 (31 Dec, before the measured run).** With the null move searched at a null window the opponent nearly always stood pat above the bound and showed no move at all: 754 of 158,000 moves had a zone. So the free null move is now searched with an open window: he must show his best line. A *threat* means that passing scores at least 50 below the static score as well as below alpha. The rules `threat`, `threat_z1`, `threat_zl`, `threat_zt` (the last also without moves that attack something) are judged by the same bars. The same small run gave `known` 62%, `seq` 60%, `wrong` 24%, `self` 95% of calls; part A's rules stay as they were.

## Games: rules fixed after the counting, before any game (31 Dec, 20:45 UTC)

The counting sent part A away and part B on (numbers below, section "Results"). All games: 20,000 charged nodes a move, one engine against itself without the rule, UHO openings in pairs, 64 MB, the free null move never charged. Quiet moves after the first, at null-window nodes of depth 3 or more where passing fails low, no check:

| arm | rule |
|---|---|
| 11 `skip` | moves off `zl` under a threat are not searched (killers and countermove excepted) |
| 12 `rank` | control: from the ninth move on, quiets are not searched (about as many moves) |
| 13 `reduce` | off the zone one ply less, on the zone one ply more |
| 14 `shuffled` | control: the same, the on/off flags dealt at random in the same share for each depth and rank |
| 15 `free` | planted: off-zone moves that fail are not charged (perfect use) |

At least 3,000 games each, and 3,000 of `reduce` directly against `shuffled`.
- `skip` passes at +40 over main (lower end above +20) and +25 over `rank`. `free` must gain at least +25, or the instrument is blind.
- `reduce` passes at +25 over main with the lower end above +10, and the direct match above zero.
- Marginal (coordinator's rule of 20:30 UTC): clear of zero but under the bar. Then next: the null move charged, and a cheap zone. Closed only if the upper end is under +5.

**Repair, 22:10 UTC.** The free null move had no node limit, and in the first series four games hung on one move each (open window, no hash scores). It is now given up after 20,000 nodes, and then the node has no zone. The 394 finished games of arm 13 (+0.9 ±20.6) and 200 of arm 11 (-72 ±28) are set aside and the arms start afresh with new openings.
Two arms are added before their first game: 16 `reply`, as 13 but with the zone of the last reply that refuted an earlier move at the same node, which costs no search; 17, its shuffled control. Same bars as 13.

**Shortened, 22:45 UTC,** at the coordinator's request, since another study needs the server. The bars stay, the samples shrink. `skip` is stopped as lost (-79 ±30 after 202 games of the second series; its upper end is far under 0). Still to play: `reduce` against `shuffled` 2,000 games, `free` 1,000, `rank` 200. Seen so far, 500 games each against main: `reduce` -6 ±17, `reply` +8 ±18, `shuffled` -5 ±18. The list was cut after seeing these; the direct match uses new openings and counts alone.

## Results (1 January 2027, 00:20 UTC)

**Neither form passes. Replaying a known sequence finds little that the engine does not already try first, and proving it costs more than the search it replaces. The threat's zone carries real information, but acting on it gained nothing in games even with the threat search free.**

### Part A: replay (400 positions to depth 14, 80 to depth 17; the same trees in all runs)
Share of all nodes, %:

| depth | `known` | `seq` | `seq+known` | `seq+known` over `known` | `wrong` | paid, `seq+known` |
|---|---|---|---|---|---|---|
| 8 | 60.5 | 57.6 | 66.4 | 5.9 [5.5, 6.2] | 29.9 | -27.9 |
| 10 | 63.5 | 60.1 | 70.0 | 6.5 [6.2, 6.7] | 32.8 | -30.5 |
| 12 | 65.4 | 61.7 | 72.2 | 6.7 [6.5, 7.0] | 34.4 | -30.6 |
| 14 | 66.7 [65.8, 67.6] | 62.7 [62.2, 63.3] | 73.6 [72.9, 74.3] | 6.9 [6.6, 7.1] | 36.5 [34.3, 38.6] | -31.2 [-32.8, -29.5] |
| 17 (80 positions) | 67.4 | - | 74.5 | 7.1 [6.5, 7.7] | - | -33.8 [-36.8, -30.6] |

- The quarter of the note is met many times over (74%), but hash move, killers and countermove alone give 67%. The remembered sequence adds 7 points (bar 10), nearly the same at every depth. Free of charge and perfect, 7% of the nodes is about 6 Elo at 55 a doubling.
- "Paid" counts all scripts, the failed ones too. It is negative for every variant: a replay must still answer every defence, and that *is* most of what the search does.
- False refutations 0.02%. `self` covers 96% of refuted moves (bar 90), but only 72 to 81% of their nodes and about 69% of calls at child depth 8 or more. So long sequences are remembered incompletely and the 7 points are somewhat too low. The cost result does not rest on that.

### Part B: the threat and its zone, counted
| at depth | 10 | 12 | 14 | 17 (80 positions) |
|---|---|---|---|---|
| perfect use, off `zl` under a threat, % of nodes | 17.7 [15.9, 19.6] | 22.6 [20.2, 25.1] | 27.5 [25.0, 30.0] | 32.5 [26.9, 37.4] |
| all later quiets, the most any such rule could save | 39.2 | 46.8 | 52.9 | 59.6 |

- 83% of later quiets under a threat do not touch `zl`. At the same depth, rank, history and null score they turn out good 0.72% of the time, moves that touch it 2.49%: ratio 0.29 [0.26, 0.32] (bar 0.5). The first reply alone (`z1`) does as well: 0.28. So the counting bars were met, the first only just (lower end 25.0), and games followed.
- Two warnings in the same data: off-zone moves under a threat still hold 47% of all good quiets, and zone facts added to the engine's own signals hardly improve a fitted chooser (good quiets lost when a quarter of their nodes is skipped: 4.5% without, 4.1% with, 0.4% for the planted one).

### Games (20,000 charged nodes, threat search free; against main unless stated; 95%)
| arm | games | Elo |
|---|---|---|
| `free`, planted | 500 | **+114 ±18** (160 more when stopped: 67 won, 19 lost) |
| `skip` | 202 | -79 ±30 (stopped early; 51 won, 111 lost, 146 drawn in the end) |
| `reduce` | 500 | -6 ±17 |
| `shuffled` | 500 | -5 ±18 |
| `reduce` against `shuffled` | 2,000 | **-3.3 ±8.9** |
| `reply`, zone from the siblings' refutations, no extra search | 500 | +8 ±18 |

- `free` shows that the match sees a gain when there is one. It is not a forecast: it knows beforehand which moves fail.
- `skip` fails. `rank` was not played, as no result of it could save `skip`.
- `reduce` fails its bar. Against flags dealt at random the upper end is +5.6, with a free threat search. The free search as built costs 10 to 50% of the nodes; a narrower one was not priced. The written rule for "closed" (upper end against main under +5) is **not** met: 500 games reach +11. My reading is that nothing useful is left once the search is paid.
- `reply` is open: 500 games cannot tell +8 from zero, and its shuffled control (17) was not played. It costs no search, only the touch test, whose time was not measured. It belongs on the list of small rules for a later tune. About 4,000 games at fixed nodes would give ±6.

### What was not done as planned
Samples were cut from 3,000 games an arm to those above, after 500 games each had been seen. The last `free` batch and `rank` were stopped once they could not change a verdict. One series was thrown away after an unlimited free search hung it. The games are at 20,000 nodes, so they say nothing about long time controls. Good and bad moves are judged by our own search, not by an outside judge.

Files: `src/replay.rs`, the arms in `src/search.rs`, `research/bet-replies-1231/` (positions, analysis, match script, outputs). The engine with `ZoneArm` 0 has main's bench, 134095.
