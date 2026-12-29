import re,html,subprocess,json,concurrent.futures as cf
def get(i):
    t=subprocess.run(['curl','-s','-m','30',f'https://openbench.duk.im/test/{i}/'],capture_output=True,text=True).stdout
    s=re.sub(r'\s+',' ',html.unescape(re.sub(r'<script.*?</script>|<[^>]+>',' ',t,flags=re.S)))
    g=lambda p:(re.search(p,s) or [None,''])[1]
    return dict(i=i,dn=g(r'Dev Network (\S*) Dev Options'),bn=g(r'Base Network (\S*) Base Options'),dt=g(r'Dev Time (\S+)'),dsha=g(r'Dev Sha (\S+)'),bsha=g(r'Base Sha (\S+)'),
      elo=g(r'Elo \| (-?[\d.]+)'),pm=g(r'Elo \| -?[\d.]+ \+- ([\d.]+)'),N=g(r'Games \| N: (\d+)'),p=g(r'Penta \| \[([^\]]+)\]'),info=g(r'Info (.{0,140})'))
with cf.ThreadPoolExecutor(6) as p: R=list(p.map(get,range(1,219)))
json.dump(R,open('ob.json','w'))
for r in R:
    if r['dt'].startswith('N=') and r['elo'] and (r['dn']!=r['bn'] or 'net' in r['info'].lower()): print(r['i'],r['dt'],r['dn'],r['bn'],r['elo'],r['pm'],r['N'],r['dsha'][:8],r['bsha'][:8],r['info'][:70],sep='|')
