# Starting the rule tune

Wait for the new net's match. Start on the main of that day. Commands run in `tune/rules-1231`.

**1. Bring the branches up to date**
- [ ] Rebase `tune-rules-1231` on main. If the net changed, `cargo test --release` again.
- [ ] Bench of the plain and of the `--features tune` build = main's bench; `bench 12` and `bench 15` equal too.
- [ ] Put the one commit of `tune-rules-1231-ob` (default feature `tune`) on top, build it with `make`, bench again, push. Note its full commit: **OB_COMMIT**, and the bench: **BENCH**.

**2. The 512-game check** (about 10 minutes of the servers)
- [ ] `python3 rules_tune.py form --check --engine <the make build> --commit OB_COMMIT --bench BENCH`. Starting values come from that engine; `form-check.json` here is today's, with both placeholders.
- [ ] Post it to `/tune/new/` as for tune 225. On the page: Alpha and Gamma `1e-9`, 32 iterations.
- [ ] At 512 games: `python3 rules_tune.py read ID`. Go on only if
  - `OnHalfSpeed` reads between -110 and -30 (positive or near 0: signs or options are wrong, stop);
  - no line says `SUM NOT WHOLE` or `?!`;
  - no crashes, no time losses.
- The other readings mean nothing here (about ±14 Elo, one sd). Do not act on them.

**3. The tune** (50,000 games, about 17 hours)
- [ ] The same `form` without `--check`; `form-main.json` is today's. 3,125 iterations.
- [ ] Write into plan.md before it ends: keep at +0.5 or more; at most two of OnFollowup, OnEvalHist, OnTtCutCredit, OnQuietSum; one of OnRfpHist, OnRfpOppWorse; OnLmrPvNode and OnCaptureWin out if below 0. **No bar moves after looking.**

**4. Reading it**
- [ ] `python3 rules_tune.py read ID --save tune-ID.json`. Every rule ±0.8 Elo (one sd). `OnNothing` should be near 0.
- [ ] Forecast into plan.md before the match. Expect +1 to +4, and nothing if small ideas are all alike.
- An interaction of two rules is split evenly between them and cannot be seen. OnRfpOppWorse fires at 48% of the nodes asked, so part of it is a plain cut of the margin.

**5. The candidate**
- [ ] Kept rules on by default, the tuned numbers in, all other rules, `OnNothing`, `OnHalfSpeed` and the counters deleted.
- [ ] If OnFollowup or OnQuietSum is kept: write their terms into the AVX-512 kernel of `src/picklist.rs` (today AVX2 code takes over there, a little slower) and run the kernel tests on an AVX-512 machine. **Before the match.**
- [ ] Time the build against main on the servers.
- [ ] 4,000 games at 60+0.6 against the exact main it was tuned on, merged at 0 or better (whether that bar covers rules as well as numbers is the owner's decision).
