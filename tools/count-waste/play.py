import subprocess,sys
exe,nodes,first,last,plies=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4]),int(sys.argv[5])
log=open(sys.argv[6],'w')
ops=[l.strip() for l in open(sys.argv[7]) if l.strip() and l[0]!='#'][first:last]
class E:
    def __init__(s):
        s.p=subprocess.Popen([exe],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
        s.w('uci');s.w('setoption name Hash value 64');s.w('setoption name OwnBook value false')
    def w(s,x): s.p.stdin.write(x+'\n'); s.p.stdin.flush()
    def go(s,pos):
        s.w('position '+pos); s.w(f'go nodes {nodes}'); last=''
        while True:
            l=s.p.stdout.readline()
            assert l,'died'
            if l.startswith('bestmove'): return l.split()[1],last
            if l.startswith('info'): last=l.strip()
e=[E(),E()]
for op in ops:
    for x in e: x.w('ucinewgame')
    pos=op; 
    for ply in range(plies):
        m,info=e[ply%2].go(pos)
        if m=='0000': break
        log.write(pos+' | '+m+' | '+info.split(' time ')[0]+'\n')
        pos+=(' ' if ' moves ' in pos else ' moves ')+m
        if ' mate ' in info or ' cp 0 ' in info and ply>60: break
for x in e:
    x.w('counts'); x.w('quit')
    for l in x.p.stdout:
        if l.startswith('CNT'): log.write(l)
