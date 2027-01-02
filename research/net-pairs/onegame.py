"""onegame.py IN.bin OUT.bin [SEED]: one position of each game, drawn at random, from unpacked records in the order of the games (a game starts where there are more men than before)."""
import random, sys
b = open(sys.argv[1], 'rb').read(); r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1); out = []; start = 0; last = 0; n = len(b) // 32; pc = [bin(i).count('1') for i in range(65536)]
m = memoryview(b).cast('H')
for i in range(n + 1):
    c = sum(pc[m[16 * i + k]] for k in range(4)) if i < n else 99
    if c > last and i: j = r.randrange(start, i); out.append(b[32 * j:32 * j + 32]); start = i
    last = c
r.shuffle(out); open(sys.argv[2], 'wb').write(b''.join(out)); print(n, 'positions,', len(out), 'games')
