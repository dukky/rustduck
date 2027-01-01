# count.py "opts" ["opts" ...] : rescues of each setting on positions 0-199 of pos.txt, 25,000 nodes each (to match the control's margin)
import subprocess,sys,re
from concurrent.futures import ThreadPoolExecutor as T
P=[l.rstrip('\n').split(';')[4] for l in open('pos.txt')][:200]
def run(o):
    p=subprocess.Popen(['./surv'],stdin=-1,stdout=-1,text=True); w=lambda x:(p.stdin.write(x+'\n'),p.stdin.flush())
    for x in ('Hash=16 SurvStat=1 '+o).split(): w('setoption name %s value %s'%tuple(x.split('=')))
    for q in P:
        w(f'ucinewgame\nposition fen {q}\ngo nodes 25000')
        while not (l:=p.stdout.readline()).startswith('bestmove'):
            if 'survivors' in l: last=l
    w('quit'); return o,re.findall(r'\[(.*?)\]',last)
with T(4) as t:
    for o,c in t.map(run,sys.argv[1:]): print(o,c,flush=True)
