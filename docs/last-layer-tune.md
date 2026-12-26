# Tuning the net's last layer on game results

Started 26 December 2026 (owner's request). Written before the first tune; results go at the end. All Elo figures are our own fixed-node games.

**What.** The head's last layer (`W3`, 32 weights, and `b3`, one bias, in each of 8 output buckets: 264 numbers) is changed at random both ways, games
are played, and what wins is kept. The numbers do not change the engine's speed, so fixed-node games are fair. The aim is the method, for the next big net; a gain on today's is welcome.

## Method

1. **Few directions, not 264 numbers.** In each bucket: the bias; the whole layer larger or smaller; then the main axes along which the layer's inputs move the eval
   (from the net's own games, positions weighted by how open they are). Each is scaled so that one unit moves the eval of that bucket by 1 engine unit (about 1/200 pawn), root
   mean square, and does not repeat an earlier one. The first four a bucket are tuned: 32 values.
2. **Each bucket is judged by its own part of the game.** Every pair of games draws its own signs. A sign of bucket b is credited with what the plus player's expected score gained while the
   game stood in bucket b, from two searches by a neutral judge (the starting layer, empty tables) at the bucket's first position and at the first one below it, or the result if the
   game ended there. In 9,000 games of two equal players at 25,000 nodes this carries 2% to 18% of the result's variance, bucket by bucket; the result alone would need about 5 to 60
   times the games for the same precision. The judge costs about 5% more nodes. The result itself is logged too, as a check.
3. **Rounds with a fixed centre.** A round is a list of numbered pairs; signs and opening follow from the number, so any mix of servers and the GTX 1080 Ti can play it. After a round
   each slope points at a place where the best value would be, if Elo falls off with the square of the distance; places are averaged by precision, with the start as one more witness.

The tuning score never counts as evidence of strength.

## Tools

| | |
|---|---|
| `cargo build --release --features lastlayer`, UCI-loop command `lastgames ...` | games on the CPU by the engine itself (`src/lastgames.rs`); a normal build does not have it |
| engine-learning, branch `net-tune-1226`, `cuda/rdlast.h` | the same on the card, same log lines; its search has the constants of a625faf0 unless they are given |
| engine-learning `port/lastlayer.cpp` | directions from games; openings as text |
| `scripts/last_layer_tune.py` | rounds, estimates, next centre |
| `scripts/net_last_layer.py` | layer out of a net file and back into one |
| `scripts/last_layer_known.sh` | the known-answer check |

## Known-answer check: rules, fixed before the first full run

- Damage: every one of the 32 directions moved by 10 units, signs at random (seed 99). The judge has the damaged layer too, so nobody knows the answer.
- `loss`: damaged against undamaged, 4,000 pairs at 5,000 nodes. No tune unless the 95% interval lies wholly beyond 15 Elo.
- Tune: 4 rounds of 3,000 pairs, step 7, prior 10, h from the loss. No look in between decides anything.
- `back`: tuned against damaged, 4,000 other openings. **Pass** if the gain is at least half the loss and its interval lies above 0. **Fail** otherwise: no real tune until the reason is found.
- Also reported: how much is still missing against the undamaged net, and the values found beside the true ones.
- A pass shows that the machinery repairs errors in the tuned directions. It does not show that today's net has any.

## Real tune: rules

- 25,000 nodes a move, 32 directions, step 7, prior 2.5 units, rounds of 6,000 pairs, at most 4 rounds (48,000 games).
- **Stop after round 1** if the sum of z squared over the 32 slopes is below 40 (chance gives 32 +- 8): then there is probably less than 2 Elo to find here. No other look decides.
- **Confirmation:** tuned net against today's, 10,000 pairs at 25,000 nodes, openings used by nothing before. Interval above 0: on to the normal long gate at 60+0.6, which alone can merge. Otherwise closed.
- Never tuned on, or checked against, a validation set.

## Results, 26 December 2026

**Known-answer check: passed.** nuremberg: damage -31.1 [-36.5, -25.8], won back +27.2 [+21.8, +32.6], against the undamaged net +3.5 [-1.7, +8.7]. Laptop (smaller):
-33.6 [-44.7, -22.6], +20.7 [+10.0, +31.4], +5.2 [-5.3, +15.7].

**Real tune, round 1:** 12,000 games at 25,000 nodes, sum of z squared 33.0, stopped by the rule (mark 40).

**Correction, same evening: that stop rested on a fault in the method.** The logs of the known-answer check, where the truth is known, show where in a game a direction's effect
appears (Elo of the whole damage, seen through each part; the matches say about 29):

| credited with | Elo seen | |
|---|---|---|
| the bucket itself (used so far) | 11.1 +- 1.3 | 38% |
| the bucket before it, alone | 8.8 +- 1.3 | a search looks ahead into the next bucket; this was thrown away |
| both | 19.8 +- 1.8 | 68%; each check alone: 18.8 +- 2.2 and 22.4 +- 3.2 |
| the result of the game | 23.2 +- 3.4 | least missed, most noise |

- So the claim that round 1 notices 2 Elo at least 95% of the time was wrong; with the old credit it was about 46%.
- Buckets 0 to 2 (up to 13 pieces) hardly matter: moving their values by 10 units costs about 2.6 of the 19.8 Elo.
- The same 12,000 games with the right credit: **sum of z squared 46.6** (chance 32 +- 8, about 1 in 20). Best guess of what the last layer still has to give 2.5 Elo, at
  most 8.0 (95%). Not evidence of a gain: the credit was chosen from other games, but after round 1 had been read once.

## The layer before the last (W2, b2, b1): looked at offline, not played

- Of the effect on the eval that equal changes of these 527 numbers a bucket have, 83 to 90% can be had from the last layer and the eval's size. What is left is spread out: the
  first 4 directions carry 21 to 34% of it, the first 8 carry 37 to 49%, 24 carry 66 to 76%. No few directions stand for the layer.
- Fitting the static eval to 25,000-node scores in 9,000 games, read on games not fitted: beyond the last layer these numbers explain 30 +- 28 units squared (sum over buckets), about 0.3 Elo
  by the measured cost of a unit. Fitted to results: nothing (-17 +- 80).
- Such fits are a poor guide anyway: for the last layer they promise 24 Elo, and the slopes measured in games support 3 +- 2% of that (old credit).
- 64 directions and 24,000 games would notice 2 Elo; a gain of 0.5 to 1 Elo would take 330,000 to 1,300,000 games to confirm.

## Round 2 of the last layer: rules, fixed before its first game

- Same 32 directions, step 7, 25,000 nodes, seed 1228, same centre (today's net): pairs 6,000 to 17,999, 24,000 new games.
- Credit: the bucket and the one before it. Sizes h by bucket from the known-answer logs, prior 2.9 units (tune/last-layer-state-1226.json, round 1 is in it).
- **Go on only if the new games alone** have a sum of z squared of at least 40. Chance passes 15%; simulated, a true 2 Elo passes 85%, 3 Elo 95%. Below: the last layer of this net is closed.
- Then the centre moves once, from all 36,000 games, and plays today's net: 20,000 pairs at 25,000 nodes, openings 40,000 to 59,999, used by nothing before. Interval above 0: the
  normal long gate. Otherwise closed, whatever the middle value.
- Expected, simulated: with 2 Elo to be had the tuned layer gains about 1.1 and the match shows it 19% of the time; with 3 Elo 1.9 and 43%; with 5 Elo 3.4 and 81%.

## A longer last attempt on this net: worked out, not recommended (26 December, 22:30 UTC)

Round 2: the 24,000 new games alone gave 45.9 (mark 40), the layer moved once, and the match gave +0.82 [-1.17, +2.80] in 40,000 games. Is there more to find?

- **The two rounds do not agree.** Each had a high sum (46.6 and 45.9), but they point different ways: the sum of products of their z is 2.4, chance is 0 +- 5.7, and 2.5 Elo to be had would give
  about 20. With wrong signs the same games give 32.4 +- 8.5, so the noise is reckoned rightly. The mark on the sum alone was too weak a test.
- **What is left:** 0.9 to 1.4 Elo on average, about 1 chance in 6 of 2 or more, none worth naming of 4 (from the slopes and the match, for four different beliefs beforehand).
- **Best design for one night:** all games around today's net, pooled with the 36,000 there are; one move (three moves gain nothing more); step 10, not 7 (twice the information a game; both players lose about 30 Elo,
  and the loss still grew with the square there); 48,000 games of tuning and a match of 80,000, about 5.3 hours.
- **It would gain about 1 Elo and the match would prove it 31% of the time, 16 to 26% if small gains were likelier to begin with.** Nothing between 20% and 40% of the games for tuning changes that by more than 2 points.

**For the next big net** (simulated, step 10, one move; Elo gained on average):

| to be had | 12,000 games | 24,000 | 48,000 | 96,000 |
|---|---|---|---|---|
| 2 | 0.9 | 1.2 | 1.4 | 1.7 |
| 3 | 1.6 | 2.1 | 2.4 | 2.6 |
| 5 | 3.2 | 3.8 | 4.3 | 4.5 |
| 8 | 5.8 | 6.7 | 7.2 | 7.5 |

So: two separate rounds of 24,000 games at step 10 (about 2 hours on 16 cores), go on only if they agree with each other (sum of products of z), one move, one match. More than 48,000 games of tuning is not worth it.
The known-answer check has to be repeated at step 10 first; the sizes h come from it.

**Openings.** Used here: 0 to 27,999 (tunes and checks) and 40,000 to 59,999 (match) of the file of 60,000. Unused: 28,000 to 39,999, and the other file of 40,000, which shares none with it (this work has not used it; the card's tunes of search constants have used parts).

## Round 3, the last on this net: rules, fixed before its first game (26 December, 22:30 UTC)

The owner decided to tune for longer. The simulation above only chose the design; its odds stand.

- **Tuning: 80,000 games** at 25,000 nodes around today's net (pairs 18,000 to 57,999, seed 1228, skip 2,000: openings 20,000 to 59,999, partly used before, which does no harm in a tune), step 10.
- **One move,** from all 116,000 tuning games, each with its own step; prior 2.9 as before. The +0.82 match has no part in it. Nothing is decided on the way: sums and agreement are only reported.
- **One final match: 70,000 games,** tuned against today's net, 25,000 nodes, the first 35,000 openings of the other file (40,000, sharing none with the first), which this work has never used. One look, at the end.
  A match cut off has no result; it is finished later or not reported.
- **Interval above 0:** the normal long gate, which alone can merge. **Otherwise the last layer of this net is closed for good.** Earlier matches are not pooled with it.
- Odds (simulated): the tuned layer gains about 1.1 Elo and the match, +-1.5, shows it 32% of the time; less if small gains were likelier to begin with. By how the games are split: 56,000 + 80,000 32%, 72,000 + 78,000 34%, 90,000 + 60,000 30%.
- For the next net: gain and agreement after 36,000 and after 116,000 games say what a longer tune adds.
