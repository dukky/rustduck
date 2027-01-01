"""wings.py LOG...: hit rates per evaluation of tables of pawn structures. LOG: for every evaluation of a search White's and Black's pawns, two little-endian u64 (from a build that writes them).
One table keyed by all pawns; one keyed by the pawns of files a-d or e-h (two lookups an evaluation, both wings in one table, apart by the key). Direct-mapped, and 4-way with the oldest replaced; it starts empty."""
import array, sys
A = 0x0F0F0F0F0F0F0F0F; M = (1 << 64) - 1
def mix(a, b, c): h = (a * 0x9E3779B97F4A7C15 ^ ((b * 0xC2B2AE3D27D4EB4F & M) << 29 | (b * 0xC2B2AE3D27D4EB4F & M) >> 35) ^ c * 0xD6E8FEB86659FD93) & M; h ^= h >> 32; h = h * 0xD6E8FEB86659FD93 & M; return h >> 20
for path in sys.argv[1:]:
    v = array.array('Q'); b = open(path, 'rb').read(); v.frombytes(b[:len(b) // 16 * 16]); n = len(v) // 2
    ids, table = {}, []
    def num(k):
        if k not in ids: ids[k] = len(table); table.append(mix(*k))
        return ids[k]
    seq = [(num((w, k, 0)), num((w & A, k & A, 1)), num((w & ~A & M, k & ~A & M, 2))) for w, k in zip(v[::2], v[1::2])]
    same = sum(a[0] == z[0] for a, z in zip(seq, seq[1:])) / n
    lone = [sum(a[i] == z[i] for a, z in zip(seq, seq[1:])) / n for i in (1, 2)]
    print(f'{path}: {n} evaluations; structures: all pawns {len({x[0] for x in seq})}, a-d {len({x[1] for x in seq})}, e-h {len({x[2] for x in seq})}')
    print(f'  same as at the evaluation before: all {100 * same:.1f}%, a-d {100 * lone[0]:.1f}%, e-h {100 * lone[1]:.1f}%')
    for size in (1024, 2048, 4096, 8192, 16384):
        out = []
        for way in (1, 4):
            sets = size // way; t1, t2 = [[] for _ in range(sets)], [[] for _ in range(sets)]; h1 = hw = both = 0
            def look(t, x):
                s = t[table[x] % sets]
                if x in s: s.remove(x); s.append(x); return 1
                s.append(x)
                if len(s) > way: s.pop(0)
                return 0
            for a, l, r in seq:
                h1 += look(t1, a); p, q = look(t2, l), look(t2, r); hw += p + q; both += p & q
            out.append(f'{way}-way: all {100 * h1 / n:.2f}%, a wing {100 * hw / (2 * n):.2f}% (both {100 * both / n:.2f}%), misses an evaluation {1 - h1 / n:.3f} / {2 - hw / n:.3f}')
        print(f'  {size:6d} entries  ' + ' | '.join(out), flush=True)
