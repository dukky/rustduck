# New net inputs: two 1/10-scale arms (26 Dec 2026)

Rules written before either arm started. Control: `a-s1` (23 Dec; H1536, `kb64-a`, 32-wide first layer with linear output, seed 1, 6.83B trained positions).
Both arms use its command, data, order and seed; they only add inputs, whose rows start at zero.

| Arm | Inputs | Where they enter | Rows | Engine cost, first unoptimised version (AVX-512 / AVX2) |
|---|---|---|---|---|
| `wide` (`--wide`) | per piece its cheapest attacker and its defence; attacked squares around both kings; mobility counts | first layer of the head (32 values a row), rebuilt from one attack pass | 12,800 | +15-19% / +11-17% cycles per node |
| `rel512` (`--rel full --rel-width 512`) | one per pair of pieces (A, V) where A attacks or defends V, by both colours, kinds and squares; V is no king | 512 of the accumulator's 1,536 columns, 256 whole products | 75,040 | about +100% / +75-95% |

Cost: desktop, 26 Dec, six interleaved rounds of bench 12 beside other jobs, so rough. Our own design throughout; the sets come from what an attack pass knows.

## Rules

- Games decide: 4,000 at 100k fixed nodes against `a-s1` on OpenBench, about ±6 Elo. Losses decide nothing.
- An arm stops at an epoch end if its val-g13 loss is more than 2% above `a-s1`'s at the same point (0.019247, 0.018900, 0.018683).
- **What speed costs.** At 76 Elo per doubling: −12 at 90% of today's speed, −18 at 85%, −24 at 80%, −35 at 73%.
- **`rel512`:** at least +20 with the lower end above +12: do the speed work. Then only timed games decide.
- **`wide`:** at least +10 with the lower end above +4: write the fast version. Its measured slowdown must cost less than the gain; the first version would cost 9 to 14. Then only timed games.

**`rel512` between +5 and +20.** The relations hold something the net lacks, but at this width they do not pay: 70-75% of today's speed (a guess) needs about +32 to +39.
Then no speed work and no second seed, except from +14 up, where seed 2 against `a-s2` decides, because seed noise could hide the bar. The next question would be a cheaper form
(256 columns, or `--rel kinds`: 7,680 rows without A's square), asked with a new 1/10 arm. Rare rows see a tenth of a full run's positions, so a full net may gain more than this arm; that is a guess, not a reason to go on.
Below +5: closed at this size.

**One seed.** Enough for a clear yes or no. Two seeds of the material mix were 4 Elo apart; with ±6 from the games the difference is known to about ±8. So +20 is safely a gain, though its size is not exact, and anything within 8 of a bar is not settled by one seed.

## Small nets on the CPU (H256, own data, 60M samples of 50M positions, validation on val-g19, one seed)

| Inputs | Loss | Gain |
|---|---|---|
| none | 0.027268 | |
| the 768 "under attack" rows of 21 Dec | 0.026888 | 1.4% |
| `wide` | 0.026155 | 4.1% |
| `--rel full`, all columns | 0.025753 | 5.6% |
| `--rel full`, 96 of 256 columns | 0.025659 | 5.9% |
| `--rel kinds`, all columns | 0.025605 | 6.1% |
| `--rel full`, all columns, and `wide` | 0.025628 | 6.0% |

The old rows were worth about +7 Elo at fixed nodes in a full net and level on the clock. How much of these larger gains is left at H1536 is unknown: a big net knows more by itself.
`kinds` is `full` without the attacker's square, a tenth of the rows, and does as well here. 50M positions are few for 75,040 rows, so this does not say which is better at 1/10 scale.
Writing to a third of the columns lost nothing here, which is why the arm uses 512 of 1,536. `wide` on top of the relations adds nothing, so there is no combined arm. Differences between the relation rows of this table are too small for one seed.
`full` runs first because it holds everything `kinds` holds: if it brings little, `kinds` is unlikely to bring more; if it pays at fixed nodes, `kinds` (arm `kinds512`, ready) is the obvious cheaper form.

## Finding what changed, on paper

Measured in bench 12: 0.60 evaluations per node, 11.6 changed relations per evaluation, 1.65 plies since the last evaluated position; 17% rebuild a side because a king crossed the middle or nothing was near.
The first version costs about 3,200 instructions per node before any wide row is added; adding 512 columns instead of 128 takes another 830.

1. **Keep the attack sets.** The first version looks up every slider that may see a changed square four times (attackers in both boards, then the set in each). Attack sets stored per square and ply make it one new lookup per affected slider; the old set is read back.
2. **Let the changes come out in bulk.** `old set XOR new set`, cut to occupied squares, gives gone and come together; only pieces on changed squares need their whole lists.
3. **One index table.** Both perspectives' row numbers from one lookup per (piece, from) pair plus a population count, instead of decoding six bytes twice.
4. **Rebuild less.** Keep a stored sum per king side, as the piece rows do, so a king crossing costs the difference and not about 30 rows a side.
5. **Skip early.** An evaluation that a cached value or a far-off margin answers needs no update.

Guess with 1 to 4: 1,000 to 1,300 instructions instead of 3,200, and with the rows about 70-75% of today's speed at 512 columns.

## Tests before the start

- Trainer: gradients against finite differences, batch trainer against the reference bit for bit on every instruction set, features against slow square-by-square versions.
- Engine (`net-inputs-games-1226` 0cd24728, on the games engine 54b8bd2b; the rows follow the net in its file): 2,000 evaluations against the trainer, mean difference 0.25 cp and at most 0.52 for both sets, on nets of 24 batches.
- Card, 26 Dec: inputs off gives the control's net byte for byte (60 batches). `wide`: z1 and its gradient equal the host's. `rel512`: after 24 batches at a high rate the piece rows differ from the CPU trainer's as much as
  they do for the checked `wide` net (62% and 64% of values equal), the relation rows less. A direct check of the relation kernels against the host is written but has not run on the card; `run.sh` makes it first and drops `rel512` if it fails.
- Trainer speed at 150 W, 700 batches: control 885k positions/s, `wide` 772k (about 2.5 h for the arm), `rel512` 552k (about 3.5 h), 256 columns 687k, all columns 315k. Memory in use 3.6 GB at 512 columns.
- The first small-net logs showed a wrong "quantized" loss for relation nets (rows read back at the wrong scale). It touched the log line only, never training, the saved rows or `eval`; fixed, with a test.

## Commands

On the desktop, in `~/agent-runs/net-inputs` (copies in `scripts/diag/net_inputs/`):

    nohup setsid bash arm.sh > arm.out 2>&1 < /dev/null &                       # waits for test 2 of the tuner, then both arms in one turn
    ~/agent-runs/gpu-search/turn.sh inputs now bash run.sh wide rel512          # the same without waiting for the tuner

Afterwards `run.log` holds `ARM ... DONE`, `LOSSES ...` and `ENGINE ... OK`. Then, per arm: `ship.sh ARM` on the laptop, and on the OpenBench server `match.py ARM` (prints the match) and `match.py ARM --go` (uploads and submits).

## Rows that fit a byte (27 Dec)

`--rel-clip 127` clamps the relation rows after every AdamW step, so their export fits an i8. Arms `rel256c` and `rel512c`: `run2.sh`, which first runs `check2.sh` on the card.
Checks passed 27 Dec 21:22 UTC: off gives the old trainers' files byte for byte (CPU and CUDA, with and without relations); the kernels equal the host's; with a box of 20 that
binds, 24 batches at a high rate give rows within 1 of the CPU trainer's for 98% of values, with 340,264 against 340,354 at the limit; a start from `rel512` exports at most 127.

Time a batch on the 1080 Ti at 512 columns, 26.9 ms against 17.5 without relations: row gradients +5.4, optimizer +3.0, forward +2.3, piece rows' backward -1.2. Row gradients in
column tiles and lists built by all threads save 2% in all (same bits); the lists matter more on a faster card, where one thread would hold it up.
