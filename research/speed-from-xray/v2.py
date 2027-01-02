import sys; sys.path.insert(0,'WORKDIR'); from var import *
def a4(d): # at the start of the node
    p=d+'/src/search.rs'
    rep(p,'''    if tt_entry.is_none() {
        engine.eval_cache.prefetch_own(key);
    }
''','',2)
    s=open(p).read(); x="    let tt_entry = engine.tt.probe(key);\n"; print(s.count(x)); s=s.replace(x,"    engine.eval_cache.prefetch_own(key);\n"+x); open(p,'w').write(s)
def back(d): subprocess.run(['git','show','HEAD:src/search.rs'],stdout=open(d+'/src/search.rs','w'),check=True); subprocess.run(['git','show','HEAD:src/evalcache.rs'],stdout=open(d+'/src/evalcache.rs','w'),check=True)
variant('s1',back); variant('s2'); variant('s4',a4)
