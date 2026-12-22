# Blind list (agent speed3-blind, 22 Dec 2026)

Written from the source and an own profile only, before reading any history of speed work.

Profile: Ryzen 5 9600X, native build of 75bc3906, 120 positions not in bench, 100k nodes each, Hash 64.
12.0M nodes, 24-25.5G user cycles (about 2050 a node), 54.7G instructions (IPC 2.2).
Dispatch slots: about 30% lost to the front end, 34% to the back end.
Op cache misses 27% of fetches; 65 instruction lines a node refilled from L2.
12.4 mispredicted branches, 11 failed store forwards (STLI) and 2.8 page walks a node.

Event counts (12M nodes): 2.51M nodes run the full move picker, 1.76M the quiescence picker.
49.9M quiets generated in the full pickers. 39% of these nodes cut off before any quiet is scored (20.5M quiets wasted);
19% cut on the TT move, 21% on a good capture. SEE runs 6.87M times in the picker, `see_ge` 5.9M times in the loop.
11.2M make_move, 6.3M evaluations, 15.1M perspective updates of which 1.98M (13%) are table refreshes.

| # | Where work is wasted or the machine is held back | Estimate | Proof |
|---|---|---|---|
| 1 | Quiets are generated, copied and tested one by one (`is_tactical_move`: two mailbox reads and a branch each) at every full node, also at the 39% that never use one. The capture-only set is exactly the tactical class in the same order, so: tactical set first, quiets written straight into their own list, and only when needed | 2-3% | Same nodes; instructions a node; test that the two sets equal the partition of the full list |
| 2 | `EvalAcc` (PSQT mg/eg, phase, npm, queens, bishops) is updated in every make and undo; only the hand-written eval reads it, never the NNUE search | 1-1.9% | Samples in `EvalAcc::shift`/`apply` are 1.9%; skip when NNUE is attached |
| 3 | Small records written field by field and read back with wide loads: `Slot.delta`/`bb_after`, `LegalState`, `MovePicker`, `Undo`. 11 failed forwards a node | 1-2% | `ls_bad_status2.stli_other` a node before and after |
| 4 | Big tables on 2 MB pages only when the kernel has free ones at the first touch: in this run 16 of 74 MB of the net and 8 of 32 MB of the eval cache. Nothing retries (`MADV_COLLAPSE`, Linux 6.1) | 0-4%, by machine | AnonHugePages in smaps; L2 dTLB misses |
| 5 | Front end: hot code does not fit L1I/op cache. Cold paths inside hot functions, monomorphised kernels, panics with formatting. Compile settings (inline limits, opt-level, function alignment, cold splitting) | 1-3% | Op cache misses and L2 instruction fills a node by build variant |
| 6 | Table refreshes: 13% of the updates, about 9% of the cycles and 46% of the DRAM fills. `prefetch_pending` skips exactly these; the table entry and its rows are loaded cold | 1-2% | DRAM fills in `refresh_fused` |
| 7 | A bad capture's exact SEE is known from the picker and thrown away; the pruning test runs `see_ge` again (592k), and ProbCut too (77k) | 0.2-0.3% | Instructions a node |
| 8 | Every evaluation stores the full 6 KB accumulator although most evaluated nodes stand pat or are pruned, so no child ever reads it | 0-1% | Count evaluated plies later used as a source; trial with stores off |
| 9 | Picker set-up: seven `Vec` headers, five `reserve` checks, a `RefCell` pool in a thread-local, for each of 4.3M pickers | 0.5% | Instructions a node |
| 10 | Per-node carrying: `SearchParams` (about 130 bytes) copied to the stack at each node, 13 arguments through two function levels, L1 tail loop of 0-3 rounds with a random exit | 0.5% | Instructions, mispredicts a node |
