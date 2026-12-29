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

# Result, 29 Dec 2026: closed

2,333 positions, 799 lines; change of loss a move (hundredths of expected score) against main at 100k nodes.

| arm | held out (1,749) | all (2,333) |
|---|---|---|
| perfect plan, strong | -0.039 [-0.136, +0.050] | -0.057 [-0.131, +0.020] |
| perfect plan, mild | -0.070 [-0.160, +0.017] | -0.078 [-0.157, -0.004] |
| free-move plans, mean of four arms | | -0.007 [-0.079, +0.061] |
| wrong plans, mean of three, strong | | +0.001 [-0.059, +0.060] |
| main at 150k nodes | -0.119 [-0.194, -0.053] | -0.102 [-0.162, -0.044] |

Information: AUC 0.859 -> 0.869 over order, history, own 100k line and one free move; plan of another position: none.
The wrong-plan control at mild strength (fm_mild.py) was not run to the end: the bar had already failed.
Scripts: scripts/fm_driver.py, fm_an.py, fm_pair.py; engine side src/freemoves.rs.
