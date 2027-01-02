# Tricks of the x-ray work, looked for elsewhere (2 January 2027)

Branch `speed-from-xray-0102`. No engine change: every try was level or slower.

## Answer

**Nothing in main gets faster from the tricks that made the x-ray inputs cheaper.** Finding the relations is 9% of the time in game positions, and the faults the tricks repair are mostly not there. Five exact changes were built and timed on AVX2; none gained, three cost 1 to 3%.

**The flag "nobody, black or white man behind the victim" on the slider rows costs +7.3% time on AVX2,** measured: 5.0 for finding, 1.0 for the added rows, 1.3 for a table three times the size. More than the 4% it was priced at on paper as its floor, and at the top of the 6 to 7% for today's finding.

## 1. Where the time is (Broadwell, AVX2, 60 game positions, clock samples by source line)

| Place | Share | Most I expected to win |
|---|---|---|
| Request of the eval cache's line when a child is made | 2.9%, at one instruction | 1% |
| Numbers of the relation rows (`Changes::rows`), with the requests for the rows (1.8) | about 4% | 0.5% |
| Sets of squares copied and tested, boards compared | about 1.2% | 0.5% |
| Exchanges (`see`, `see_ge`) | 2.9% | closed in December: 0.7% removable at most |
| Scoring and picking quiets | 4.1% | in vectors already, one mask |

The rest is closed by earlier rounds: piece rows 14%, refreshes 7%, relation rows added 12%, final layers 9%.

What the questions found in the shipped relation code:

- **State kept for each position that the boards could tell:** 512 bytes of attack sets, copied and tested at each update. The search reads them too (`maps`).
- **Branches on "did this one change":** none left; changes are always written and counted if they are some.
- **Several loops where one mask would do:** one loop over pieces, one for what came and one for what went. In the x-ray code two plain loops beat one joined loop.
- **The two sides numbered apart:** yes, in one loop; the tables were 16 KB.
- **Fresh stores read back wider:** the board's squares are (`codes`), but the lines show no wait worth a try (about 0.1%).

## 2. What was built, and what it did

Time a node against main; bench 134095 each. A and B are two arrangements of the code; an identical copy read between -0.2 and +0.3 in all runs. Ranges cover the noise of one build; between builds there is about half a point more.

| Change | A | B |
|---|---|---|
| numbers from 4 KB of tables in place of 16 | +1.1 ± 0.3 | |
| that, and the eval cache's line requested by the node that reads it, not when its move is made | +3.1 ± 0.3 | |
| the same, requested at the start of the node | +3.2 ± 0.3 | |
| steps of pawns, knights and kings from the line the sliders' lines are on, not from 8 KB of their own | +0.5 ± 0.2 | +0.5 ± 0.3 |
| squares between king and slider worked out in place of a 32 KB table (`legal_state`) | +1.5 ± 0.2 | +1.6 ± 0.3 |
| one more copy and test of the attack sets, as a measure of what one costs | +0.9 ± 0.2 | +0.6 ± 0.3 |

- **The early request earns its 2.9%:** without it about 2 points are lost. A costly line in a profile can be the cheapest place to wait.
- **Smaller tables did not help.** In main these tables are read often enough to stay near; more instructions for each number cost more.
- **Leaving out the copy** could win about 0.6 points at the very most, less what working out the old sets again would cost. Not built.

The first two also pass all tests on ARM. Nothing here touches the AVX-512 path, so Zen 5 was not timed.

**A trap worth knowing.** My first run said -1.4% for two of these. The builds were not what their names said: `tar` keeps old file times, so cargo took new sources for old ones and handed out the last engine again. The scripts now touch the files and stop if two builds are the same file.

## 3. The flag for the man behind the first one

Built on the shipped relations (`research/speed-from-xray/behind.patch` and `behind.rs`): each slider row in three kinds, by what stands behind its victim as seen from the slider. The flagged rows are copies of today's, not rows of zeros, so the traffic is real and the play the same. With other values in the flagged rows the sums equal a definition found by walking (tests of `rel`, AVX2).

| Against main | A | B |
|---|---|---|
| finding alone, nothing listed | +5.1 ± 0.3 | +5.0 ± 0.3 |
| with the changed rows, all in today's table | +6.0 ± 0.3 | +5.9 ± 0.2 |
| **with a table three times as large** | **+7.5 ± 0.3** | **+7.1 ± 0.2** |

**Almost for free it is not.** While the relations look at a slider, its second man costs one more look; but sliders whose first man and attack set are unchanged have to be found too, and each slider row that changes needs the flag worked out. At 1.1 Elo a percent the flag must bring +8 at equal nodes; the full triples brought +9.2.
Work left in the finding: the flag for each listed row is worked out from scratch (about 25 instructions). I guess 1 to 1.5 points there, so 6% at best.
