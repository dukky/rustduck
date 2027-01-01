"""auto.py, in ~/lines on the server of the nets: steps A, B, E, C, D, F of docs/lines-2027-01-01.md section 5, one after the other, with its stop rules.
The rules only save machine time; verdicts are made by hand. Ends by itself; a net that fails is tried once more, then the run stops. Environment: END."""
import os, subprocess, sys, time
def say(x): print(time.strftime('%H:%M:%S', time.gmtime()), x, flush=True)
def have(): return {tuple(l.split('\t')[:3]): float(l.split('\t')[5]) for l in open('results.tsv')} if os.path.exists('results.tsv') else {}
def nets(step, seed, h, arms, needed=True):
    say(f'STEP {step} seed {seed} columns {h}: {" ".join(arms)}')
    for _ in range(2):
        subprocess.run([sys.executable, 'arms.py', str(seed), str(h), '100'] + arms)
        left = [a for a in arms if (a, str(seed), str(h)) not in have()]
        if not left: break
    else:
        say(f'FAILED {left}')
        if needed: sys.exit(1)
    say(f'END OF STEP {step}')
H = lambda a, s=1, h=256: have()[a, str(s), str(h)]
nets('A', 1, 256, ['base', 'norel', 'drop', 'drop+line', 'drop+line-2'])
lost = H('drop') - H('base'); back = (H('drop') - H('drop+line')) / lost if lost > 0 else 1.0
swap = back >= 0.25
say(f'dropping the sliding attacks loses {100 * lost / H("base"):.2f}% on H, lines win back {100 * back:.0f}%: replacement {"goes on" if swap else "stops for tonight"}')
nets('B', 1, 256, ['line', 'mix'])
gain = 100 * (min(H('base'), H('mix')) - H('line')) / H('base')
add = gain >= 0.15
say(f'line against the better of base and mix {gain:+.2f}% on H: addition {"goes on" if add else "stops for tonight"}')
nets('E', 1, 128, ['base', 'line', 'plant-base', 'plant-line', 'plant2-base', 'plant2-line'])
c = (['two', 'xray', 'line-enc'] if add else []) + (['drop+two-2', 'drop+mix-2'] if swap else [])
if c: nets('C', 1, 256, c)
form = 'line-enc' if add and H('line-enc') < H('line') else 'line'
d = (['norel', 'drop', 'drop+line-2', 'drop+mix-2', 'drop+two-2'] if swap else []) + ([form, 'mix', 'two'] if add else [])
if d:
    nets('D', 2, 256, ['base'] + d)
    # About 50 minutes a net.
    wide = ['base'] + ([form] if add else []) + (['drop', 'drop+line-2'] if swap else [])
    if float(os.environ['END']) - time.time() > 3000 * len(wide): nets('F', 1, 512, wide, False)
say('ALL DONE')
