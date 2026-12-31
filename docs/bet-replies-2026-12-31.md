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
