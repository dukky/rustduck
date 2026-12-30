Tests of many-core machines on Vast (docs/rented-machines-2026-12-29.md). Both need the rental tool of branch `vast-trial-1223`
(`trial.py` in `~/agent-runs/trial5080/code`) and a Vast key; each destroys its machine when it ends, and a timer does so if it cannot.

    python3 cputest.py MAX_DOLLARS MACHINE:bid MACHINE:on-demand ...   # speed with 1 game up to one a thread, about 5 minutes a machine
    python3 cpurent.py MACHINE MINUTES bid|on-demand NAME                # an OpenBench worker with the account for rented machines; at most $0.115 a machine

Run cputest.py first: thread counts say nothing. Renting needs the owner's word.
