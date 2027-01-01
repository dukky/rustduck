# Does the short search go wrong at two leaves? Test of "search discoveries"

1 January 2027, branch `discoveries-0101`. Proposal: [search-discoveries](search-discoveries-2027-01-01.md).
Sections 1 to 4 were written and committed before any result, and before reading the related branches.

## 1. What the proposal needs to be true

Training moves evaluations. The proposal moves two of them: the leaves behind the short search's scores of the old
leader A and the later leader B. For that to help, (a) moving just those must change the short search's choice,
(b) the leaves must really be misjudged in the wanted direction, and (c) the move must be small beside the net's normal error.

Criticism, before the test:

- A leaf's value is held in place by its neighbours. Raise B's leaf and the opponent takes the next best reply; lower A's
  and we take our next best move. A principal-variation leaf is one of many that hold a score up.
- In the normal search B is not scored on that leaf at all: it is refuted at a null window with reductions. The
  full-window replay may end at a leaf the normal search never visits.
- A net cannot move one position. What it learns spreads to the neighbours, which may be what makes it work, or what
  makes the identity of the leaf irrelevant (then "extra deep labels anywhere under B" does the same).
- "The deeper score was right" says nothing about the short line's last position. That can be measured: search the leaf itself.
- Selected roots are 2.3% of roots. If the 4x search is worth about 150 Elo at these budgets (76 per doubling measured at 100k nodes) and
  the selected roots hold 29% of its gain, **perfect** capture is worth about 45 Elo; each factor below multiplies that.

## 2. The instrument

Cargo feature `disc` (nothing changes without it): each search value carries the evaluation that supplied it, and the line to it,
through cut-offs by stored results as well (a side table holds the source of every stored score). Check: the source's value, with its sign,
must equal the returned score.

Roots: fresh Rustduck self-play (3,000 nodes a move, random openings), real game history, several roots per game at least six plies
apart. One 100k-node search each with empty tables; short = last finished iteration by 25k nodes, long = by 100k.
Eligible: long score within 450. **Selected** = another move leads and the score is at least 50 higher. Also a random sample of all other switches,
and of roots with no switch. A short search from empty tables is the same search by construction.

Per root, with everything fresh for each search:

1. Replay A and B alone, full window, at the short search's depth; note the two leaves LA and LB.
2. Arms, short search (25k) again, choice recorded:
   - **P** (the note's test): eval of LA's board moved 100 against A, LB's 100 towards B; also 50, 200, 400.
   - **R**: the same at a random evaluated position of the same replay, same side to move, like ply; four draws.
   - **T** (root push): A's score −100 and B's +100 at the root itself. Same size in all.
   - **H** (what a net would do): the smallest change of the net's last layer that moves exactly these two leaves by exactly these
     amounts, applied to every evaluation; control **HR** = the same built from the random leaves, four draws.
   - **S**: the leaves behind A's and B's scores *in the normal search itself*, not the replay.
   - **I**: P repeated, each time at the leaves that now hold the scores, up to 16 rounds; control at random leaves. Counts how many leaves must move.
   - zero shift: must reproduce the choice always.
3. P, H, R, HR, T again with 100k nodes: still B at the end?
4. Lines: does the long line of B leave the short line, where, and at whose move? Is LB's position on it?
5. Search LA and LB themselves (50k nodes): was the net wrong there, in the needed direction, and by how much? Compare leaves found the same way at no-switch roots
   (the normal error).

Value of a choice: two outside judges, 1M nodes after the move, mean expected score (the archive's scales). They only judge.
Gain = value(choice) − value(A), zero where a replay fails, a leaf has no evaluation, or nothing changes. Mean over **all** selected roots; intervals resample games.

**Planted error.** At no-switch roots plant −200 at the leaf of the good move (single board, and as a last-layer change). Where that
makes the short search err, run the same procedure blind (loser = what it now plays, winner = the good move) and see whether it repairs.

## 3. Bars

Share E = (gain of arm − gain of its random control) / gain of T.

- **PASS**: lower end of E's 95% interval above 20%, for P or H at size 100, **and** at least a third of the selected roots have a leaf wrong in the needed direction by
  25 or more on 50k nodes, **and** the repaired choice survives 100k nodes as often as T's.
- **PARKED**: upper end of E below 20% for both P and H, with the instrument working.
- **MARGINAL**: between.
- Instrument works if: zero shift 100%; source value = score in at least 95% of replays; T chooses B in at least 60% of selected roots;
  the procedure repairs at least half the planted errors that caused a wrong choice. Otherwise inconclusive.

"All switches" is reported with the same arms and the gain times how often they occur.

**Added 14:29 UTC, after a smoke test of the code on four games (24 switches, 1 selected, no judges) and before any result.** There 0 of 17 single-board plants of −200 at the good move's leaf made
the search go wrong: one leaf seldom carries a choice, so that plant may give too few cases to grade the instrument. A *thick* plant is added: lower the good move's current leaf again and again (up to 12 times) until the move is dropped, then run the repeated
repair (I, 8 rounds) blind. The instrument's fourth condition may be met by either plant: at least half of the wrong choices repaired, and more than with random leaves.

**Added 16:25 UTC, after the answer of the registered test (P 5%, H 0.5% of the root push: failed) and before the second one.** Side arm S, the leaves that held the scores in the *normal* search, gave 31% [23, 39]. But its control
came from the replay, whose positions the normal search may never visit, and S was one of several arms. Second test, on fresh games (seed 20270102):
- leaves of A and B in the last finished iteration of the normal search; control: four draws from positions evaluated in that same iteration under the same root move, same side to move, like ply;
- the same 100 each way, from the most local to the most general lesson: single board; boards within 4 squares' difference, fading; within 8; last layer;
- the boards' own truth: both leaves (and both random ones) set to the value of an own 50k search there, at most 200 away (absolute labels in place of the preference).

Reading: *single board* confirmed if its lower end is above 20%. But a net cannot move a single board, so the idea **lives only if a spreading form does** (last layer: lower end above 20%: PASS; within 4 squares only: MARGINAL, next step is to measure how far a real training step
spreads). If the upper end is below 20% for 4 squares, 8 squares and last layer alike: **PARKED**, whatever the single board says.

## 4. If it lives

Smallest honest training test: fine-tune only the small layers of the present net from mined pairs, games at fixed nodes between nets; rivals at equal
cost: random switches, same positions with absolute labels, extra deep root labels, ordinary training. First a planted error the pipeline must learn.
