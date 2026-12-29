# A 1/10 net that also sees captures (29 December 2026)

Research branch. **Design, written before training.** Origin: `tactical-rank-1229`, "Where the net is asked, and what it was taught": the best move is a capture or promotion in 46% of
the positions where the search asks the net, and in 6% of our training positions, because generator and converter drop positions by the kind of the move played.

## What the raw files showed (60 MB heads of April 2024, 26.8M and 29.7M positions)
| file of the same month and games | in check | no score | played move capture or promotion | captures usable per position kept | of 6,000 usable captures: best move noisy | median distance static to 500-node search |
|---|---|---|---|---|---|---|
| `min-v2.v6`, what we train on | 3.2% | **18.3%** | 11.1% | 0.171 | 78% | 47 |
| `min-v2` | 4.8% | 4.4% | **16.0%** | **0.225** | 83% | 65 |
| quiet positions kept, either file | | | | | 5 to 6% | 15 to 16 |

- **The file we converted had been filtered before us.** Its publisher had already blanked the score of about a third of the captures and the more tactical ones: the missing ones are in "no score". Taking the captures from it would have
  given the milder two thirds. The `min-v2` file of the same month holds them. Labels are the same: 99.4% of the positions in both heads have equal score and result (the rest are positions that occur more than once).
- So the figure of 0.18 captures per position kept is really 0.225.

## The one change
- **Control `a-s1`** (seed 1): 7.83B positions read, 6.83B trained on; 57.2% Lc0, 42.8% our own; every position read with chance 0.37, none twice.
- **`captures-s1`**: same command, seed, length, shape and trainer; only the list of files differs. **18.4% of the Lc0 part** (10.5% of all positions read, about 0.82B) are captures and promotions, not in check, |score| up to 10,000,
  taken from `min-v2` of April, May and June 2024 (three of the control's five months). The other Lc0 files get 81.6% of their share. Our own part is untouched: its captures were never written and would need new games.
- **Why this share:** it is the raw rate, what the Lc0 part would hold had nobody filtered it, so no number is chosen by us. The share of positions with a noisy best move goes from 6% to about 14%. Matching the search's 46% would take half of all
  positions from the quiet ones, and the study found quiet positions worth more per node; the first captures should teach the most. The price: a "no gain" here does not rule out a larger share.
- **How many distinct ones:** to be read as rarely as the control's, 0.82B / 0.37 = 2.2B. The three months hold about 2.0B (13B raw positions, 26.4 GB of download), so each is read with chance about 0.41, none twice.

## Checked
- **Label:** the score belongs to the position itself, before the capture, from the mover's side in the file and White's in our record. It is the value of Lc0's search, which saw the capture. Same units as the other files (scale 1.0).
- **Result weighting:** lambda 0.5, half score, half result, for every record alike. The sign of the score agrees with the result as often as in quiet positions (95.6 against 95.8% where |score| > 200). `--wdl-skip` goes by result against score only.
- **Trainer and loader drop nothing by move:** a record does not even hold the move.
- **Mixing:** chunks of 65,536 records of all files in random order, every fourth record, through a buffer of 67M: the new files are spread like the others. The shares are set by `--data-weight` (branch `net-data-1226`), whose trainer is byte for byte the control's when no weights are given.
- March 2024 is not used, nor any validation set. Existing files are only read.

## Measures before games
Held-out: 1M captures and 1M quiet positions from December 2023 (`min-v2`), a month in neither net. Besides `val-g13`, `val-g19`, `val-t80-mar`, which hold no captures.
Two seeds of the control (`a-s1`, `a-s2`) differ by 0.11, 0.11 and 0.04%. The arm `own-60` had 30% fewer Lc0 positions: 0.76% worse on `val-t80-mar`, and played −0.8 [−6.9, +5.3]. This net has 18% fewer quiet Lc0 positions, so about 0.4% worse on quiet Lc0 is expected and no alarm.

**No games are asked for if any of these holds:**
1. loss on the held-out captures less than 2% better than `a-s1`;
2. loss on held-out quiet or on `val-t80-mar` more than 0.76% worse;
3. `val-g13` or `val-g19` more than 0.3% worse (our own part is unchanged).

**Games** (coordinator): 4,000 at 100,000 nodes a move against `a-s1`, engine `54b8bd2b`. Pass: lower end of the interval above zero. +5 or more: a second seed. Expected chance of a pass: 1 in 4 at most.
