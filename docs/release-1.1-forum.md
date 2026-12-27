**Rustduck 1.1**

Rustduck 1.1 is out: https://github.com/dukky/rustduck/releases/tag/v1.1

Rustduck is a UCI engine written in Rust, Apache 2.0.

- Strength: +89 Elo (+81 to +97) against 1.0, 1,500 games at 60+0.6. Self-tested 3716 (3710-3722) on the CCRL Blitz scale, not an official CCRL rating.
- Evaluation: larger network, (768x64 -> 1536)x2, with weights by king square and by the opponent's material and queen.
- Search: retuned, double singular extensions, time management that uses the opponent's clock.
- Speed: 48-61% more positions per second than 1.0 on the x86 machines we timed.
- Fixes for `searchmoves`, `movetime` and several rare draw and tablebase cases.

Binaries for Windows, Linux and macOS are on the page. Most PCs want the `avx2` file.

Most of Rustduck's code is written by AI coding agents. The network is trained on its own games and on Leela Chess Zero data (test80, ODbL). Thanks to the Lc0 contributors and to everyone who tested 1.0.
