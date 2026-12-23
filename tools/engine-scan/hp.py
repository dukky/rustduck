import sys,time,re; sys.path.insert(0,'.'); from uci import E
for exe in sys.argv[1:]:
    t=time.time(); e=E(exe,{}); t1=time.time(); e.new(); t2=time.time(); e.go('position startpos','nodes 1'); t3=time.time()
    r=[]
    for k in range(5): a=time.time(); e.go('position startpos moves e2e4','nodes 1'); r.append((time.time()-a)*1000)
    try:
        s=open(f'/proc/{e.p.pid}/smaps_rollup').read(); print(exe,re.findall(r'(Rss|AnonHugePages):\s+(\d+)',s))
    except Exception: pass
    print('%s start %.0f ms, ucinewgame %.0f ms, first go %.2f ms, later %.2f ms'%(exe,(t1-t)*1e3,(t2-t1)*1e3,(t3-t2)*1e3,sorted(r)[2]))
    e.new(); 
    for n in (100000,1000000,10000000):
        _,i=e.go('position fen r1bq1rk1/pppn1ppp/3bpn2/3p4/2PP4/2N1PN2/PPQ2PPP/R1B1KB1R w KQ - 2 8',f'nodes {n}'); e.new()
    e.quit()
