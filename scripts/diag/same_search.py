#!/usr/bin/env python3
"""Do two builds of the engine search alike? Everything they print but times is compared: depths, scores, nodes, moves.

    python3 scripts/diag/same_search.py OLD NEW [--searches 2000] [--nodes 5000] [--tb DIR] [--options N] [--jobs 3]

Positions come from short games the OLD engine plays from scripts/openings.txt, given with their moves, so that
repetitions and the fifty-move clock are part of them; the hash table stays full from search to search.
  bench       depths 1 to 14
  searches    --searches searches with --nodes nodes each
  some root moves only: 300 searches with `searchmoves`
  tables      with --tb: 600 endgames of 3 to 7 pieces, some with a running clock, 400 close to the fifty-move draw, and 300
              searched at clock 0 and then at two later ones with the hash table still warm,
              tables of DIR in use: both engines must find files, answer known positions and search differently for them
  options     with --options N: every spin or check option the search has, N values each at 12 positions, then
              300 random sets of values. Build both with `--features tune` to have all of them.
  threads     NEW alone, 4 threads: node limit, stop, move time (times are not compared)
Exit code 1 if anything differs."""
import argparse, os, random, re, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
ROOT = Path(__file__).resolve().parents[2]
SKIP = {'hash', 'threads', 'moveoverhead', 'ownbook', 'usennue', 'ponder', 'nodetmbase', 'nodetmscale', 'tmbasepct', 'tmopponentclockpct', 'syzygyprobelimit',
        'scoredropmargin', 'scoredropextendpct'}  # not the search, or only its time


class Engine:
    def __init__(self, path, options=()):
        self.p = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        self.listed = self.until('uci', 'uciok')
        for o in ('Hash value 16', *options): self.say('setoption name ' + o)
        self.told = self.until('isready', 'readyok')  # what it says about its options
    def say(self, line): self.p.stdin.write(line + '\n'); self.p.stdin.flush()
    def until(self, line, last):
        self.say(line); out = []
        while True:
            x = self.p.stdout.readline()
            if not x: raise RuntimeError(f'the engine died after {line!r}')
            out.append(x.rstrip())
            if x.startswith(last): return out
    def go(self, position, limit='nodes 5000'):
        self.say(position)
        return [re.sub(r' (time|nps) \d+', '', x) for x in self.until('go ' + limit, 'bestmove')]
    def close(self): self.say('quit'); self.p.wait(10)


KNOWN = (('8/8/8/4k3/8/3QK3/8/8 w - - 0 1', 'wdl 2 '), ('8/8/8/4k3/8/3qK3/8/8 w - - 0 1', None), ('8/8/8/4k3/8/3NK3/8/8 w - - 0 1', 'wdl 0 '))  # queen, queen en prise, knight
USED = 'position fen 8/5k2/8/3r4/3P1K2/8/1R6/8 b - - 0 1'  # taking the pawn or the rook leads into the tables


def tables_work(path, folder):
    """Raises unless this engine finds tables in the folder, answers known positions from them and searches differently because of them."""
    e = Engine(path, (f'SyzygyPath value {folder}',)); found = re.search(r'syzygy: (\d+) tables found', '\n'.join(e.told))
    if not found or int(found[1]) == 0: e.close(); raise RuntimeError(f'{path} finds no tables in {folder}')
    for fen, want in KNOWN:
        e.say(f'position fen {fen}'); got = ' '.join(x for x in e.until('tbprobe\nisready', 'readyok') if 'wdl' in x)
        if want and want not in got + ' ': e.close(); raise RuntimeError(f'{path}: {fen} should be {want}, the tables say {got!r}')
    on = e.go(USED, 'depth 9'); e.close(); e = Engine(path); off = e.go(USED, 'depth 9'); e.close()
    if on == off: raise RuntimeError(f'{path} searches as if it had no tables')
    return int(found[1])


def games(path, count, plies, rng):
    e = Engine(path); out = []
    lines = [x.strip() for x in open(ROOT / 'scripts/openings.txt') if x.strip() and not x.startswith('#')]
    for _ in range(count):
        start, _, moves = rng.choice(lines).partition(' moves '); moves = moves.split()
        e.say('ucinewgame')
        for _ in range(plies):
            m = e.go(f'position {start}' + ' moves ' * bool(moves) + ' '.join(moves), f'nodes {rng.choice((150, 300, 600))}')[-1].split()[1]
            if m in ('0000', '(none)'): break
            moves.append(m); out.append(f'position {start} moves ' + ' '.join(moves))
    e.close()
    return out


def attacked(board, sq, white):
    """Is sq attacked by White (or Black)? board: square 0..63 -> letter."""
    f, r = sq % 8, sq // 8
    def at(a, b): return board.get(b * 8 + a) if 0 <= a < 8 and 0 <= b < 8 else None
    own = lambda c, kinds: c is not None and c.isupper() == white and c.upper() in kinds
    if any(own(at(f + a, r + (-1 if white else 1)), 'P') for a in (-1, 1)): return True
    if any(own(at(f + a, r + b), 'N') for a, b in ((1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1))): return True
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            if not (a or b): continue
            for d in range(1, 8):
                if not (0 <= f + a * d < 8 and 0 <= r + b * d < 8): break
                c = at(f + a * d, r + b * d)
                if c is None: continue
                if own(c, 'Q' + ('B' if a and b else 'R')) or (d == 1 and own(c, 'K')): return True
                break
    return False


def endgames(count, rng):
    out = []
    while len(out) < count:
        kinds = ['K', 'k'] + [rng.choice('PPPRRNBQpppprrnbq') for _ in range(rng.choice((1, 2, 3, 3, 4, 5)))]
        squares = rng.sample(range(64), len(kinds)); board = dict(zip(squares, kinds))
        if any(k in 'Pp' and not 8 <= s < 56 for s, k in board.items()): continue
        white = rng.random() < .5
        king = squares[1 if white else 0]
        if attacked(board, king, white): continue  # the side not to move stands in check
        rows = []
        for r in range(7, -1, -1):
            row = ''.join(board.get(r * 8 + f, '1') for f in range(8)); rows.append(re.sub('1+', lambda m: str(len(m[0])), row))
        out.append(f"position fen {'/'.join(rows)} {'w' if white else 'b'} - - {rng.choice((0, 0, 0, 7, 60, 94))} 80")
    return out


def compare(what, a, b, positions, options=(), limit='nodes 5000'):
    """How many of the positions are searched alike."""
    x, y = Engine(a, options), Engine(b, options); same = 0; shown = 0; nodes = 0
    for p in positions:
        u, v = x.go(p, limit), y.go(p, limit)
        nodes += int((re.findall(r' nodes (\d+)', '\n'.join(u)) or [0])[-1])
        if u == v: same += 1
        elif shown < 2:
            shown += 1; k = next((i for i, (g, h) in enumerate(zip(u, v)) if g != h), min(len(u), len(v)) - 1)
            print(f'  {what} {options} {p}\n    old {u[k]}\n    new {v[k]}')
    x.close(); y.close()
    return same, len(positions), nodes


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('old'); ap.add_argument('new'); ap.add_argument('--searches', type=int, default=2000); ap.add_argument('--nodes', type=int, default=5000)
    ap.add_argument('--tb'); ap.add_argument('--options', type=int, default=0); ap.add_argument('--jobs', type=int, default=3); ap.add_argument('--seed', type=int, default=1)
    a = ap.parse_args(); a.old, a.new = os.path.abspath(a.old), os.path.abspath(a.new); rng = random.Random(a.seed); bad = 0
    if Path(a.old).read_bytes() == Path(a.new).read_bytes(): print('REFUSED: both are the same program, of course they search alike'); sys.exit(1)
    pool = ThreadPoolExecutor(a.jobs)
    def tell(name, results):
        nonlocal bad
        r = list(results); same, all_, nodes = (sum(x[i] for x in r) for i in range(3)); bad += same != all_
        print(f'{name}: {same} of {all_} alike, {nodes} nodes', flush=True)
    bench = lambda e: [re.search(r'(\d+) nodes', subprocess.run([e], input=f'bench {d}\nquit\n', capture_output=True, text=True).stdout.splitlines()[-1])[1] for d in range(1, 15)]
    u, v = bench(a.old), bench(a.new); bad += u != v; print('bench 1 to 14:', 'alike' if u == v else 'DIFFERENT', v[-1])
    pos = games(a.old, 60, 150, rng); rng.shuffle(pos)
    if a.searches:
        chosen = [rng.choice(pos) for _ in range(a.searches)]
        tell('searches', pool.map(lambda c: compare('searches', a.old, a.new, c, (), f'nodes {a.nodes}'), [chosen[i::a.jobs * 4] for i in range(a.jobs * 4)]))
        squares = [f + r for f in 'abcdefgh' for r in '12345678']  # most of these moves are illegal and passed over
        some = [' '.join(rng.choice(squares) + rng.choice(squares) for _ in range(600)) for _ in range(20)]
        tell('some root moves only', pool.map(lambda x: compare('searchmoves', a.old, a.new, pos[:15], (), f'nodes {a.nodes} searchmoves {x}'), some))
    if a.tb:
        with tempfile.TemporaryDirectory() as nothing:  # an empty folder must not pass for tables
            for e in (a.old, a.new):
                try: tables_work(e, nothing)
                except RuntimeError: continue
                print('the check for tables is broken: it accepts an empty folder'); sys.exit(1)
        try: counts = [tables_work(e, a.tb) for e in (a.old, a.new)]
        except RuntimeError as x: print('TABLES NOT IN USE:', x); sys.exit(1)
        bad += counts[0] != counts[1]; print(f'tables in use in both: {counts[0]} and {counts[1]} files, an empty folder is refused')
        ends = endgames(600, rng)
        near = [re.sub(r'- - \d+ 80$', f'- - {rng.randint(86, 100)} 120', x) for x in endgames(400, rng)]
        tell('tables, clock at 86 to 100 of 100', pool.map(lambda c: compare('tables', a.old, a.new, c, (f'SyzygyPath value {a.tb}',), f'nodes {a.nodes}'), [near[i::a.jobs * 2] for i in range(a.jobs * 2)]))
        warm = [[re.sub(r'- - \d+ 80$', f'- - {clock} 120', x) for clock in (0, rng.randint(40, 60), rng.randint(51, 99))] for x in endgames(300, rng)]
        tell('tables, the same ending at a low and then at higher clocks', pool.map(lambda c: compare('tables', a.old, a.new, c, (f'SyzygyPath value {a.tb}',), f'nodes {a.nodes}'),
             [[p for x in warm[i::a.jobs * 2] for p in x] for i in range(a.jobs * 2)]))
        tell('tables', pool.map(lambda c: compare('tables', a.old, a.new, c, (f'SyzygyPath value {a.tb}',), f'nodes {a.nodes}'), [ends[i::a.jobs * 2] for i in range(a.jobs * 2)]))
    if a.options:
        e = Engine(a.new); listed = e.listed; e.close(); old = Engine(a.old); bad += old.listed != listed; old.close(); todo, all_ = [], []
        for x in listed:
            m = re.match(r'option name (.+?) type (spin|check) default (\S+)(?: min (\S+) max (\S+))?', x)
            if not m or m[1].replace(' ', '').lower() in SKIP: continue
            if m[2] == 'check': values = ['false' if m[3] == 'true' else 'true']
            else:
                lo, hi, d = int(m[4]), int(m[5]), int(m[3])
                values = [v for v in {lo, hi, *(rng.randint(lo, hi) for _ in range(a.options))} if v != d]
                all_.append((m[1], lo, hi, d))
            todo += [(m[1], v) for v in values]
        def one(t):
            r = compare('option', a.old, a.new, rng.sample(pos, 12), (f'{t[0]} value {t[1]}',), 'nodes 3000'); return r
        print(f'{len(all_)} numbers and {len({t[0] for t in todo}) - len(all_)} switches, {len(todo)} settings')
        tell('one option at a time', pool.map(one, todo))
        def mixed(_):
            o = tuple(f'{n} value {rng.randint(lo, hi) if rng.random() < .3 else max(lo, min(hi, d + rng.randint(-(hi - lo) // 10, (hi - lo) // 10)))}' for n, lo, hi, d in all_ if rng.random() < .5)
            return compare('options', a.old, a.new, rng.sample(pos, 6), o, 'nodes 3000')
        tell('random sets of options', pool.map(mixed, range(300)))
    e = Engine(a.new, ('Threads value 4',)); n = 0
    for p in pos[:20]: n = max(n, int((re.findall(r' nodes (\d+)', '\n'.join(e.go(p, 'nodes 100000'))) or [0])[-1]))
    t = time.time(); e.go('position startpos', 'movetime 300'); moved = time.time() - t
    e.say('position startpos'); e.say('go infinite'); time.sleep(.5); t = time.time(); e.until('stop', 'bestmove'); stopped = time.time() - t; e.close()
    ok = n < 130000 and .2 < moved < .6 and stopped < .2; bad += not ok
    print(f"4 threads: {'fine' if ok else 'WRONG'}; most nodes for a limit of 100,000: {n}; 300 ms a move took {1000 * moved:.0f}, stopping {1000 * stopped:.0f} ms")
    print('ALIKE' if not bad else 'DIFFERENT'); sys.exit(bad != 0)


if __name__ == '__main__': main()
