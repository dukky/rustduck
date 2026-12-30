> Blind review by a fresh agent (Claude Sonnet 5.6), 30 December 2026, at the owner's request. Not checked line by line; its ranges and odds are judgement.

# Rustduck: blind progress and process review (30 Dec 2026)

Read-only. No tests run. Evidence: plan.md (sampled), ladder/OpenBench logs, queue-state log, docs/development.md,
standing-rules.md, the CCRL Blitz page (list of 25 Dec). Earlier review/audit docs not opened; where plan.md quotes one, I say so.

## Answer first

- Strength is real and still rising: 3376 (6 Nov) to 3731.6 (29 Dec), self-tested.
- What pays now: better nets, one joint tune per net, speed. Small search rules barely pay.
- Top 10 is about 27 points away on paper (3759), more likely 30 to 70 in practice, and the line rises about 5 a month.
- The two biggest process problems: we measure poorly at the top end (no official rating, anchors mostly below us,
  self-play worth only about a third on the list), and work is spread over too many side lines while the record grows unreadable.
- Big step I would take: teach the net from our own deep searches, using the exact GPU copy of our search.

## 1. Progress

Ladder history (self-tested; early rows +-18, later +-6 to 14):

| Date | Rating | Gain | Mainly |
|---|---|---|---|
| 6 Nov | 3376 | | |
| 13 Nov | 3562 | +186 | bug fixes, standard search, first nets |
| 21 Nov | 3617-3640 | +60 to +80 | nets, search |
| 5 Dec | 3670 | +30 to +50 | Lc0 data, nets |
| 12 Dec | 3690 | +20 | net shape |
| 21 Dec | 3696.7 (4,500 games) | about +5 | a very busy week, little to show |
| 29 Dec | 3731.6 (600 games) | +35 | new king layout, tune, double singular, speed, threat net |

What produced strength (self-play Elo; the list gets perhaps 0.3 to 0.6 of it):

| Source | Measured | Cost | Verdict |
|---|---|---|---|
| Threat (attack relation) net | +24.7 [16, 33] at 60+0.6; +16 [3, 28] on the ladder | one rented full training, several 1/10 nets, inference work | best single step in weeks |
| Joint SPSA tune (24 Dec) | +10.5 [6, 15] | 24,000 games, about an hour of the fleet | best Elo per compute |
| King layout and head nets | +12 at 10+0.1, +4 at 60+0.6 | about $5-7 each | good |
| Double singular extension | +6.1 at 60+0.6 | one gate | rare search win |
| Speed (1.0 to 1.1) | +45% positions/s on Zen 5 | agent time | my estimate +25 to +40 of 1.1's +85 (not measured) |
| Small search rules, last two weeks | mostly level or negative | plan quotes 1,500-2,500 core-hours per long-game Elo, nets 15-25 | stop |
| Data-mix reshuffles (five 1/10 nets) | none beat today's mix | GPU time | settled |
| 13+ "leap" ideas (28-29 Dec) | 0 Elo | two days, many agents and servers | cheap per idea, but see 2 |
| Threads, GPU search, MCTS, transformer planning | 0 on the single-CPU list | substantial | side lines; the GPU engine is now an asset (part 4) |

Queue history: STC 42 merged / 101 rejected; LTC 9 / 30; net-gate 12 / 25; speed-ups 132. Summed Elo of merged tests
(inflated by selection): about 1,040 in 1-14 Nov, then 170, 90, 100 per half month. The easy period ended mid-November.

Where time was wasted:
- 12-21 Dec: very high activity, almost no ladder movement. Self-play gains then were not reaching the list.
- Long-standing faults in our own heuristics (history ignoring bad entries, the `improving` term in LMR doing nothing)
  were found only after many tuning and screening rounds built on top of them. Fault scans should come before tuning.
- Ceiling tests with bars the sample could not resolve (below).
- Side lines that cannot move the target number.

## 2. Process (in order of cost)

**a. The target is not measured directly.**
- No official CCRL entry for 1.0 (17 days) or 1.1 seen on the list page; `docs/releases.json` has `ccrl: null`.
- Only 2 of the 15 ladder anchors are above us; mean score about 0.64. Our own rule says such sets read high.
- A 16 December note in the repo mapped 1.0's result on another list (CCI) to about 3650-3660 CCRL, against our 3690.
  One-opponent evidence the other way: 1.1 was level with Clover 9.1 (3727 on the 12 Dec list) at 60+0.6.
- Start: ask CCRL testers to rate the release; replace the anchors below 3600 with engines at 3750-3790.
  Change: ladder at milestones only, 3,000 games; 600-game ladders (+-12) decide nothing.

**b. The record has become the bottleneck.** plan.md is 380 KB; single table cells run to thousands of characters;
442 of 709 commits since 19 Dec are plan or docs. It says it is "kept short on purpose". Every session and agent pays
for this in usage, and stale "closed" entries hide in it.
- Change: one page (target, running, next three, blocked) plus a one-line-per-idea ledger
  (idea, result, interval, games, reopen condition). Everything else goes to dated files.

**c. Verdicts are sharper than the data.**
- "Net that learns where mistakes cost most": picked minus random +22.6 [4.3, 40.6], bar +25, CLOSED. The effect is
  real and above zero; the test could not tell 22.6 from 25. That is "inconclusive".
- plan.md's own second look says most of the leap studies could exclude only 16 to 45 Elo. The move-quality measure
  is good to about +-56 Elo per comparison.
- Change: before a ceiling test, require that the bar and zero differ by at least two interval half-widths; three
  outcomes (pass, dead, inconclusive); a bar missed inside the noise is never written "closed".

**d. Breadth over depth with agents.** Thirteen bets in a night finds nothing big if each gets a thin test.
- Start: at most one big bet and two shipping items at a time; a written expected list-Elo and kill rule per item;
  an independent reader of the bar before the run, not after.
- Keep: fixed rules before results, controls and plants, code review before merge. These are good and unusual.
- Stop for now (usage is short): transformer work, eight-thread work, further GPU compiler polish, data-mix arms,
  search screens expected under +4, more read-outs of the current net.

**e. Two test systems.** GitHub LTC gates cost on the order of 100 runner-hours each (the queue's own figure for the
running one: 113) while OpenBench has nine servers. Consider: all SPRTs on OpenBench, GitHub for CI, ladders and releases.

**f. Releases.** "No quick point releases" conflicts with a list target: only released versions get rated.
The threat net is a clear reason for a 1.2 once a long ladder confirms it. Owner's decision.

## 3. Top 10

- List: CCRL Blitz, single CPU, 25 Dec 2026. Tenth is about 3759 (plan's figure; I could not fetch the pure 1CPU page,
  and the combined best-versions page is consistent with it). First about 3793.
- Ours: 3731.6, 95% interval 3719.7-3743.5 from games and listed anchor errors. Self-tested, not official. Real
  uncertainty is wider: hardware, time scaling, anchor choice. I would say 3690-3745.
- Rank: about 20th to 28th if the number is right (20 entries without an 8CPU/4CPU label are at 3732 or more, plus
  single-CPU versions of engines listed by their multi-CPU entry).
- Line: rising about 5 a month (plan's figure), so about 3775 by end of March. Need about +45 by then. Plan records
  self-play converting at about 0.3, so that is roughly 100 to 150 self-play Elo.

Ordered route (list points; guesses unless marked; they do not simply add):

| Order | Step | Range | Cost |
|---|---|---|---|
| 1 | Finish the running tune of the threat net (at its 60+0.6 gate) | 0 to +6 | running |
| 2 | Threat-net speed, AVX2 first: it gained +34 on AVX-512 but +18 on AVX2 (measured), and much testing hardware is AVX2 | +3 to +10 | agent time |
| 3 | Release 1.2, get it rated | 0 Elo; removes about +-30 of doubt | small |
| 4 | Second-generation threat net: full recipe, next inputs (sliding through one blocker), width against speed | +6 to +18 | GPU rent, tens of dollars with screens |
| 5 | Tune again after it, 50,000 games, with the three saved parameters; then one per net | +2 to +7 | fleet hours |
| 6 | Deep-label net (part 4) | 0 to +25 | under $30 to decide |
| 7 | One or two large search changes chosen from where the threat net's gain arises | 0 to +8 | gates |

Expected sum about +30, wide range +12 to +60. My odds of top 10: about 10% by end of March, 30 to 40% by end of 2027.
The plan's own guesses (10% and 40%) look fair to me.

## 4. A big next step

Candidates:

| | Idea | For | Against |
|---|---|---|---|
| A | Teach the net from our own deep searches at large scale, on the exact GPU copy of the search | Labels with 10x the effort (50k nodes against 5k) become cheap; deep labels never judged in games; large headroom | 27 Nov: 20k-node labels hardly moved loss; five times more positions did better |
| B | Tune the whole output side of the net by game results (hundreds of millions of games on rented cards) | the method recovered a planted -31 on 32 values | found nothing on today's net at 32 values; noise grows with more values |
| C | Much larger attack-relation net (more relation kinds, more width) with staged or lazy computation to pay for it | builds on the one thing that just worked | more of the same; speed cost already about 30% |

Not proposed: a big net only at important nodes. The project's GPU-help test found that free answers from
1,000-node searches at 6+ plies, used as evaluation, gave -3 (at most +16 as hash cutoffs).

**I would do A.** Why: your own data say our labels are the weak part (error against 1M-node searches 0.065 for our
data, 0.040 for Lc0's), and at 10,000 nodes a move, free 500-node values at quiet nodes were worth about
+105 even when values moved only a fifth of the way toward them. The GPU engine makes the missing experiment cost dollars instead of a week of fleet.
It also gives something of our own: a loop (net, deep self-search, better net) that improves each generation.

Cheapest killing experiment:
1. Precheck (hours): confirm the GPU engine can search arbitrary given positions with the threat net and matches the
   CPU. I did not verify this.
2. Sample 30-50M positions from inside our search and from our games (not only game positions). Label each at
   50,000 nodes. About 2 trillion nodes: roughly 5 h on a rented RTX 5090 (plan's estimate of about 105M nodes/s,
   not measured), about $3; or a day on the servers.
3. Two 1/10-scale or last-stage arms on identical positions, sampling and result weight: deep scores (L) against the
   current kind of score (C). Also compare each with the unchanged net. Two seeds.

Pass bar, fixed now: at 100,000 nodes, 8,000 games a comparison, L minus C at least +12 Elo with the lower bound above
zero in both seeds pooled, and L not below the unchanged net. Then 10+0.1 at least +8. Dead if the upper bound of
L minus C is under +12. Otherwise inconclusive: one repeat with twice the positions, no more.
A last-stage fine-tune can mislead (your lambda case), so a pass buys one full-scale training, not a merge.

Chance it passes: about 35%, my judgement.

## Where I am unsure
- I read plan.md in samples; some items may be further along than I think.
- The split of 1.1's gain between speed, net and search is my estimate.
- Elo ranges in part 3 are judgement, not measurement.
- The tenth-place figure and the monthly rise are taken from plan.md.

Sources: [CCRL Blitz list](https://computerchess.org.uk/ccrl/404/)
