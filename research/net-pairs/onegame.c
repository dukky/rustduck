// onegame < records > out: one position of each game, drawn by chance (reservoir), from unpacked 32-byte records in the order of the games (a game starts where there are more men than before).
#include <stdint.h>
#include <stdio.h>
#include <string.h>
int main(void) {
    static uint8_t buf[32 << 16], keep[32]; uint64_t x = 88172645463325252ull, n = 0, g = 0; int last = 0; size_t k; uint32_t in = 0;
    while ((k = fread(buf, 32, 1 << 16, stdin)) > 0)
        for (size_t i = 0; i < k; i++) {
            uint64_t o; memcpy(&o, buf + 32 * i, 8); int c = __builtin_popcountll(o); n++;
            if (c > last && in) { fwrite(keep, 32, 1, stdout); g++; in = 0; }
            last = c; in++; x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            if (x % in == 0) memcpy(keep, buf + 32 * i, 32);
        }
    if (in) { fwrite(keep, 32, 1, stdout); g++; }
    fprintf(stderr, "%llu positions, %llu games\n", (unsigned long long)n, (unsigned long long)g); return 0;
}
