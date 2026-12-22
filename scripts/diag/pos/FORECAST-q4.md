# Forecast for q4-s1 against ctl-s1 in games (100k nodes)

Written 22 Dec 17:57 UTC, before I had seen any score of that match. Data: nets-vs-ctl.txt.

- Held-out search positions: q4-s1 has 0.60% lower error than ctl-s1 (-93e-6 [-134, -54]); ordinary ones -0.28% (interval includes 0).
- l5-s1 has 1.71% lower search error (-264e-6 [-305, -215]) and equal ordinary error, yet reads -6.5 [-13.4, +0.3] in games.
- If the search set ranked nets as games do, L5 should have won clearly. It does not, so the set gives no usable signal for q4.
- **Forecast: about 0, +1 Elo with an 80% range of -8 to +10; chance that the final score is above 0: 55%.**
- If the search set were right in sign, q4 would be positive but behind L5's prediction. A clearly negative q4 is a second miss for the set.
