Fixed 28 Dec 2026, 22:21 UTC, before any result.
Test: positions from book lines (3 per line), fresh tables, loss of the chosen move in points of expected score (x100) judged by main,
1 thread, 5M nodes after the move. Intervals 95%, bootstrap by line.
Ceiling = loss(8 threads, N total nodes) - loss(1 thread, N total nodes), N = 1M; also expressed as the node factor on the
1-thread curve (125k..2M) and in Elo by games at equal total nodes. Step 3 only if ceiling >= 25 Elo.
A form counts if, 8 threads at equal TIME against today's 8 threads, it recovers >= 1/4 of the ceiling and its interval excludes zero.
Because several forms are tried on one set, the best one must repeat this on a second, fresh set of positions, then in games.
Must say no: today's 8 threads run twice; random skipping at the same rate as the busy table (wrong signal).
Must be found: 1 thread at N against N/2.
