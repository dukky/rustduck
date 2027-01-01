"""Follow trace.py. Test the Q leader against the runner-up's Q score."""
from pathlib import Path

p = Path('probe.rs')
s = p.read_text()
assert 'TRIED.with' in s
s = s.replace('in &shortlist[..2]', 'in &shortlist[..1]')
assert s.count('-INF, INF') == 2
s = s.replace('-INF, INF', '-shortlist[1].0 - 1, -shortlist[1].0')
p.write_text(s)
