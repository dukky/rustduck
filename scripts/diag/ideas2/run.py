import subprocess,sys,os,gzip
# run.py BIN OUT start end nodes [Opt=val ...]; env SHADOW passes through
B,out,a,b,n=sys.argv[1:6]; opts=sys.argv[6:]
L=open(os.path.dirname(os.path.abspath(__file__))+'/pos.fens').read().split('\n')[int(a):int(b)]
p=subprocess.Popen([B],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
def w(s): p.stdin.write(s+'\n'); p.stdin.flush()
w('setoption name Hash value 256')
for o in opts: k,v=o.split('='); w(f'setoption name {k} value {v}')
o=gzip.open(out,'wt',3)
for i,f in enumerate(L):
    w('ucinewgame'); w('position fen '+f); w(f'go nodes {n}' if n[0]!='d' else f'go depth {n[1:]}'); info=''
    o.write(f'# {int(a)+i}\n')
    for l in p.stdout:
        if l[:2] in ('N ','E ','P ','Q '): o.write(l)
        elif l.startswith('info') and ' pv ' in l: info=l
        elif l.startswith('bestmove'): o.write('B '+l.split()[1]+' | '+info.strip()+'\n'); break
o.close(); w('quit')
