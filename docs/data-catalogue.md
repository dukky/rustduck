# Data catalogue (21 Dec 2026)

Where the project's training data, validation sets and nets live, how many copies exist, and what can go.
Written after the desktop's E drive (data SSD, `/mnt/e`) dropped off the SATA bus under sustained writes on
21 Dec and came back after a cable reseat; E is now treated as unreliable (read gently, never write).
Audit was read-only; nothing was deleted or copied. A private version with full paths per machine is kept
outside the repository.

Devices: **desktop** (WSL root on the C NVMe, plus drives D = 1 TB HDD archive, E = 2 TB SSD (unreliable),
F = 1 TB USB), **gateway** (small server), **VPS** (five datagen/OpenBench boxes), **laptop**.

## Free space (21 Dec)

| device | free | project data |
|---|---|---|
| desktop WSL root | 38 GB of 246 | ~190 GB |
| desktop E (unreliable) | 146 GB of 1.9 TB | ~179 GB |
| desktop D (HDD) | 332 GB of 932 | ~126 GB |
| desktop F (USB) | 382 GB of 932 | none |
| gateway | 4.6 GB of 38 | 1.1 GB |
| VPS (each) | 63-84 GB | 4-7 GB |
| laptop | 88 GB | ~22 GB |

## Production training set (116 sources) and validation

| data | size | copies |
|---|---|---|
| pool8 (3.2B positions) | 62.6 GB | desktop root + D |
| own self-play ci9 s62-s118 | 5.4 GB | **desktop root only** |
| own self-play D2023-D2073 (in-mix subset) | 9.8 GB | **desktop root only** |
| own self-play D2004-D2022, L1009 | 4.4 GB | desktop root + laptop (one file sha-checked, rest size-checked) |
| T80 2024 Jan, Feb | 15.2 GB | **desktop root only** (public, regenerable) |
| T80 2024 Apr, May, Jun | 30.3 GB | desktop root + D + E |
| VPS seed 900001, unscaled (252.4M positions, 11 files) | 0.8 GB | desktop root (sha-checked) + E + gateway + VPS |
| `val-g19.bin` = `val-current.bin` (cc197d3b6c0d5de9) | 34 MB | desktop root + E |
| `val-t80-mar.bin` (4a9e293275e1b1ea) | 64 MB | **desktop root only** |

Total production data ~128 GB. The GPU run's VPS file list currently reads the E copies; the desktop-root
copies are identical (sha256 against the sidecars) and should be used instead.

Do not train on: the two `-ls910` VPS files (23.1M positions, labels at 910/1024; kept on E, gateway, VPS),
any validation set, or the T80 March 2024 month (only its 2M-position val cut exists anywhere).

## Nets

Shipped nets live in git. Float checkpoints of the production continuation, the threat net and the threat
control were copied off E on 21 Dec (sha-checked; 6.6 GB on the desktop root). The experts main-stage
checkpoint (parent of the production net) and the 1/30-scale arms from 15-20 Dec are still only on E.
Older experiment nets (Nov to early Dec) sit on the desktop root (~14 GB) and the D archive (~19 GB).

## Single points of failure

1. **Own self-play in the production mix, 15.2 GB (~4.5B positions): desktop root only.** Not
   regenerable in practice (old engine commits, tens of CPU-days).
2. T80 2024 Jan + Feb (15.2 GB): desktop root only (public, but hours to re-download and convert).
3. `val-t80-mar.bin`, `val-g12/g13`: desktop root only; `val-g19`: desktop root + E only. The laptop's
   `val-current.bin` still points at the November set (`valL1008`).
4. 45 agent scratch dirs (~17 GB) moved to E minutes before it failed, plus two older archives (7.8 GB): E only.
5. Experts main-stage checkpoint (~1.8 GB essential): E only.
6. Everything on the desktop root is one WSL disk image on one NVMe drive.

## Backup proposal (awaiting owner approval)

Copy to D (one stream, low priority, sha256 compare after each file), optionally a second copy on F:
own self-play incl. unused files (24.4 GB), T80 Jan/Feb + T80 val (15.3 GB), all validation sets
(0.35 GB, also to the laptop), the rescued checkpoints (6.6 GB), the experts main-stage essentials from E
(~1.9 GB) and the logs/summaries of E's run dirs (< 1 GB). About 49 GB; D keeps ~280 GB free.

## Removal candidates (awaiting owner approval)

| what | GB | why |
|---|---|---|
| E: third copy of T80 2024 Apr-Jun | 30.3 | two other copies |
| E: text originals of D2084/D2101 | 9.3 | packed and verified |
| E: build dirs and CUDA download | 15.0 | regenerable |
| E: kernel/profiling scratch nets | 8.7 | scratch |
| E: label-scale check bins, extra VPS copy | 2.7 | duplicates |
| D: external-trainer format test (two 8 GB copies of one slice) | 15.7 | parked 13 Dec |
| desktop: pool8 compression test, packed text original, pool8-duplicate seeds | 4.3 | duplicates |
| desktop: perf cache, old builds | 2.8 | regenerable |
| desktop: superseded experiment nets | ~8 | results recorded |
| desktop: stale agent scratch dirs | up to ~18 | scratch |
| laptop: Nov-era augmented data and samples | 8.2 | superseded |
| E: T80 2023 Jun-Dec (only if no 2023 experiment is planned) | 57.0 | public, never used |

## Corrections to earlier notes

- The 20 Dec VPS batch is 111M unscaled positions (7 files), not 67M; usable unscaled VPS data totals
  252M (141M + 111M), plus 23M tainted `-ls910`. The earlier "275.4M, 252M unscaled, 23M ls910" is correct.
