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
