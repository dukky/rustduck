import sys; from pgnscan import games
base, inc = float(sys.argv[1]), float(sys.argv[2]); O={'rd':[],'opp':[]}; big=[]; N=0;hard=0;depthlow=0
for f in sys.argv[3:]:
    for gi,(h, ms) in enumerate(games(f)):
        stm = 1 if ' b ' in h['FEN'] else 0; names=[h['White'],h['Black']]; clk=[base+inc]*2
        for i,(mv,v,d,t) in enumerate(ms):
            s=(i+stm)&1; nm='rd' if names[s].startswith('rust') else 'opp'
            us=clk[s]-.01; soft=min(us/20+inc, us/2)*1.07; H=min(3*soft, .8*us)
            if nm=='rd':
                N+=1
                if t>=H*.99: hard+=1
                O[nm].append(t-H)
                if t-H>.02: big.append((round(t-H,3),t,round(H,3),round(clk[s],2),i,d,mv,f[-20:],gi))
            clk[s]+=inc-t
big.sort(reverse=True); print(N,'moves; at hard limit',hard,'%.2f%%'%(100*hard/N),'over by >20ms',len(big),'>100ms',sum(b[0]>.1 for b in big)); print(*big[:12],sep='\n')
