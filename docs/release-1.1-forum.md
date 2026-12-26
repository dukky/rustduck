**Rustduck 1.1 released**

Rustduck 1.1 is out: https://github.com/dukky/rustduck/releases/tag/v1.1

Rustduck is a free UCI engine written in Rust (Apache 2.0). New since 1.0: a larger network, a search tuned for it, about
50-60% more positions per second on the PCs we timed, and fixes for `searchmoves` and several rare draw and tablebase cases.

In our own test it scores 3715 (95% interval 3709-3720, 3,000 games at 120+1, 1 thread) on the CCRL Blitz scale;
1.0 scored 3690 (3676-3704). That is self-tested, not an official CCRL rating, and other testers may well get less. In a
direct match at 60+0.6 (1,036 games) 1.1 beat 1.0 by 86 Elo (75 to 96); such matches exaggerate the gain against others.
Both were measured just before a last fix for slow play in endings the tablebases have decided; the fix does nothing unless
the tables cover the position on the board.

Binaries for Windows, Linux and macOS are on the page. Most PCs want the `avx2` file, which also uses AVX-512 where the
CPU has it. Pondering, MultiPV and Chess960 are not supported.

The code is written by AI coding agents (mostly Anthropic's Claude) under my direction, and changes to its play are tested
in games. The network is trained on our own games and on Leela Chess Zero data (test80, ODbL). Thanks to the Lc0
contributors and to everyone who tested 1.0. Bug reports are welcome on GitHub.
