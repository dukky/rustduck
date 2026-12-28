Bar, fixed 28 Dec 2026 before any result.
Positions: 800 UHO lines x 3 stages; lines 0-199 dev (choose strength / variant), 200-799 held out (verdict). Loss = expected score in hundredths, judged by main at 1M nodes, interval by line.
(a) perfect plan (own moves of deep line, ply 3,5,7,9, below root only): held-out loss change vs main at 100k at least as large as main at 150k gives, and interval below 0.
(b) free-move plan, not charged: at least 1/3 of (a), interval below 0.
Info: plan feature adds held-out log-loss/AUC beyond order + history + 100k line + one free move, interval above 0; plan of another position / wrong side must not.
Controls that must say no: plan of another position; wrong-side plan; leak control: line of the second-best root move.
Planted: 150k / 200k / 400k nodes must be found.
If (a) fails: closed.
Amendment for the first look at 23:43 UTC (new timetable; written after seeing only 67 positions): all lines done so far, arms A and Amild both reported against n150; B0, B0mild, B2, B2mild against them. The dev / held-out split stays for a final verdict.
Amendment 23:50 UTC, after the first look: added control = wrong plans at MILD strength (random legal, second-best line, other position), same positions. (a) mild counts only if it also beats their mean with an interval below 0.
