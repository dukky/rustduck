import sys,json,random; sys.path.insert(0,'.'); from uci import E
eng=sys.argv[1]; n=int(sys.argv[2])
d=[x for x in json.load(open('drops60.json')) if x['kind']=='fall' and x['eng']==eng]; random.Random(1).shuffle(d)
sf=E('/opt/homebrew/bin/stockfish',{'Hash':64,'Threads':1})
out=open(f'sf_{eng}.jsonl','w')
for x in d[:n]:
    r=dict(x); base='position fen '+x['fen0']+' moves '
    sf.new(); bm,i=sf.go(base+' '.join(x['uci'][:x['n_a']]),'nodes 700000'); r['sf_a']=i[-1]['score']; r['sf_bm']=bm
    mv=x['uci'][x['n_a']]; r['mv']=mv
    if mv!=bm: _,i=sf.go(base+' '.join(x['uci'][:x['n_a']+1]),'nodes 700000'); r['sf_mv']=-i[-1]['score']
    else: r['sf_mv']=r['sf_a']
    _,i=sf.go(base+' '.join(x['uci']),'nodes 700000'); r['sf_c']=i[-1]['score']
    out.write(json.dumps(r)+'\n'); out.flush()
