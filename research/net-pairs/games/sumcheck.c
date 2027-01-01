// sumcheck FILE.ap POSITIONS.bin C: the largest sum that the rows of all pairs make in any column, over all positions (32-byte records) and both sides, in wide
// arithmetic. The engine adds them in 16 bits (src/rel/slow.rs). From the reviewer's check, 1 January 2027.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static uint64_t B[64][64];
int main(int c, char **v) {
    if (c != 4) return 2;
    int C = atoi(v[3]), wd = 2 * C, top = 0; size_t n = 883584ull * wd; int8_t *w = malloc(n); FILE *f = fopen(v[1], "rb");
    if (wd > 256 || !w || !f || fread(w, 1, n, f) != n) { puts("FAILED: the rows"); return 1; }
    for (int a = 0; a < 64; a++) for (int b = 0; b < 64; b++) {
        int df = b % 8 - a % 8, dr = b / 8 - a / 8;
        if (a != b && (!df || !dr || abs(df) == abs(dr))) { int s = 8 * ((dr > 0) - (dr < 0)) + (df > 0) - (df < 0); for (int x = a + s; x != b; x += s) B[a][b] |= 1ull << x; }
    }
    if (!(f = fopen(v[2], "rb"))) { puts("FAILED: the positions"); return 1; }
    uint8_t r[32]; long N = 0;
    for (; fread(r, 1, 32, f) == 32; N++) {
        uint64_t occ; int sq[32], pc[32], m = 0; memcpy(&occ, r, 8);
        for (uint64_t o = occ; o; o &= o - 1, m++) { sq[m] = __builtin_ctzll(o); pc[m] = r[8 + m / 2] >> 4 * (m & 1) & 15; }
        for (int p = 0; p < 2; p++) {
            int black = (r[27] == 1) != (p == 1), k = 0, id[32]; int32_t s[256] = {0};
            for (int i = 0; i < m; i++) if (pc[i] == 5 + 8 * black) k = sq[i];
            int t = (black ? 56 : 0) ^ (k % 8 >= 4 ? 7 : 0);
            for (int i = 0; i < m; i++) id[i] = (pc[i] >> 3 == black ? 0 : 384) + (pc[i] & 7) * 64 + (sq[i] ^ t);
            for (int i = 0; i < m; i++) for (int j = i + 1; j < m; j++) {
                int a = id[i], b = id[j], g = __builtin_popcountll(B[sq[i]][sq[j]] & occ);
                if (a % 384 < 64 && b % 384 < 64) continue;
                if (a > b) { int z = a; a = b; b = z; }
                const int8_t *x = w + (size_t)(3 * (a * (1535 - a) / 2 + b - a - 1) + (g > 2 ? 2 : g)) * wd;
                for (int z = 0; z < wd; z++) s[z] += x[z];
            }
            for (int z = 0; z < wd; z++) if (abs(s[z]) > top) top = abs(s[z]);
        }
    }
    printf("SUMS: largest %d over %ld positions\n", top, N);
    if (N < 100000 || top > 10000) { puts("FAILED: too large, or too few positions"); return 1; }
    return 0;
}
