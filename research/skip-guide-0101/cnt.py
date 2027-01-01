import subprocess,re,sys
P=[l.rstrip('\n').split(';')[4] for l in open('pos.txt')][9001::10]
for o in sys.argv[1:]:
    c='setoption name SurvStat value 1\n'+''.join('setoption name %s value %s\n'%tuple(x.split('=')) for x in o.split())+''.join(f'ucinewgame\nposition fen {p}\ngo nodes 100000\n' for p in P)
    p=subprocess.Popen(['nice','-19','./m12'],stdin=-1,stdout=-1,text=True); 
    import threading; threading.Thread(target=lambda:(p.stdin.write(c),p.stdin.flush())).start(); k=0; last=''
    for l in p.stdout:
        if 'survivors' in l: last=l
        if l.startswith('bestmove'):
            k+=1
            if k==len(P): break
    p.stdin.write('quit\n'); p.stdin.close(); a=eval(re.search(r'keep (\[.*?\])',last)[1]); N=len(P)*1e5; print(f'{o:36} values a node {a[0]/N:.4f} captures {a[1]/N:.4f} kept {a[2]/N*1000:.2f} per 1000 nodes, kept of asked {a[2]/a[0]*100:.0f}%',flush=True)
