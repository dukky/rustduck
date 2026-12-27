# How others grow and check training data, and what it means for us (27 December 2026)

Read from release notes, network logs, recipe texts and papers; no engine code. "Measured" figures are the authors' own.

## What engines do between nets
- **Mostly they add.** Halogen has dropped nothing since 2024 (5.3B, 9.5B, 14.8B, 24.2B positions; [log](https://github.com/KierenP/Halogen-Networks/releases)). Caissa keeps a sliding window
  (21.3B, read about 15 times; [log](https://github.com/Witek902/Caissa-Nets/releases)). RubiChess swapped its oldest quarter in 2023 ([log](https://github.com/Matthies/NN)). Viridithas adds and sometimes weights new data up
  ([history](https://github.com/cosmobobak/viridithas/blob/master/notes/networkhistory.txt)): all data beat recent data alone by +20.1 ± 2.7, new alone beat old alone by +20.8 ± 3.1 (small nets).
- **Stockfish** kept its positions and changed the labels: Leela (BT4) scores on 2B positions about +3.9, on [74B more](https://github.com/official-stockfish/Stockfish/commit/4488343cf6) about +6.0 at long time control.
- **More data** (from a newer engine, so freshness is mixed in): Halogen 14.8B to 24.2B [+12.6 ± 4.9](https://github.com/KierenP/Halogen-Networks/releases/tag/df9e042a); Viridithas +5.6 ± 3.0 and +1.1 ± 1.2.
- **Relabelling with one's own net** lost or gave little (Viridithas −3.1 ± 2.7, later +3.7 ± 2.4 with a much stronger teacher).
- **A last stage nearer to game results:** Berserk [+11.7 ± 4.2](https://github.com/jhonnold/berserk/pull/610), Halogen [+6.9 ± 3.5](https://github.com/KierenP/Halogen-Networks/releases/tag/7b44b83b), Viridithas +2.4 ± 1.7; a hotter version lost 57.
- **Piece-count balance:** Halogen [+13.2 ± 5.0](https://github.com/KierenP/Halogen-Networks/releases/tag/c57e7be4); Stockfish uses it too.
- **Acceptance** is by games everywhere it is stated. Held-out loss is logged by some (Caissa, Stockfish's recipe), trusted by nobody found.

## Papers
- Replacing all data each round tends to collapse, adding avoids it ([generative models](https://arxiv.org/abs/2404.01413)). KataGo's window grows more slowly than its data, about 4 reads per new sample ([paper](https://arxiv.org/abs/1902.10565)).
- Repeats: up to 4 passes nearly free, little after 16 ([language models](https://arxiv.org/abs/2305.16264)). Ten times the label time gave no visible gain in [searchless chess](https://arxiv.org/abs/2402.04494).
- No published test of our exact question was found: a small net of fixed size, billions of positions, replace or add.

## Ours beside it
- 21.2B positions (43% own at 5,000 nodes, 57% Leela 2024), each read about 5.8 times in a full run: in the range of the engines above, not small.
- Shares of the same sources: five arms, all within noise. Repeats do cost: 2.2B positions read three times against 6.8B read once **−19.5 [−27.8, −11.2]** at 1/10 scale.
- Tried already: material mix (+4.4 at 1/10, −0.6 [−4.5, +3.4] at full size), positions from inside the search (22% share, failed offline), later scores as labels (closed), low-rate last stage (+4.0 [−0.1, +8.1], kept).

## Worth testing, in this order
1. **Leela BT4 labels** on a part of our Leela positions, as a separate copy. Strongest evidence. Needs the owner's yes ("not for now", 26 Dec).
2. **A short last stage nearer to game results**, from the shipped net, judged at 60+0.6. Refuted if the upper end is under +3.
3. **What the last stage reads:** newest own data and best labels only, against the whole pool. Refuted the same way.
4. **More unique data:** new own games whenever servers idle; other engines' published data (on hold, owner).
5. Search positions at about 3% instead of 22%: weakest, last.
