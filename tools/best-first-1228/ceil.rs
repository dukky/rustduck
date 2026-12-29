use std::collections::HashMap;
const GRID:[u64;9]=[500,1000,2000,4000,8000,16000,32000,64000,128000];
const BIG:u64=1<<40;
#[derive(Default,Clone)] struct N{kids:Vec<usize>,a:Vec<i32>,b:Vec<i32>,j:i32,uci:String}
#[derive(Clone,Copy)] enum C{No,Leaf(usize),Exp(usize)} // Exp(kid) for >=, Exp(MAX)=all kids for <=
struct R{o:Vec<(u64,i32,String)>,n:Vec<N>}
fn up(s:i32)->i32{ if s>29000{-(s-1)}else if s< -29000{-(s+1)}else{-s}}
fn win(x:i32)->f64{1.0/(1.0+(-(x.clamp(-3000,3000) as f64)/300.0).exp())}
struct Rng(u64); impl Rng{fn n(&mut self)->u64{self.0=self.0.wrapping_add(0x9E3779B97F4A7C15);let mut z=self.0;z=(z^(z>>30)).wrapping_mul(0xBF58476D1CE4E5B9);z=(z^(z>>27)).wrapping_mul(0x94D049BB133111EB);z^(z>>31)} fn below(&mut self,k:usize)->usize{(self.n()%k as u64) as usize}}
// cheapest proof that value(p)>=t (ge) or <=t, by searches A
fn cost(r:&R,p:usize,t:i32,ge:bool,out:&mut Vec<(usize,C)>)->u64{
    let x=&r.n[p]; let mut best=(BIG,C::No); let mut sub=vec![];
    for (i,&v) in x.a.iter().enumerate(){ if (ge&&v>=t)||(!ge&&v<=t){best=(GRID[i],C::Leaf(i));break;} }
    if best.0>500 && !x.kids.is_empty(){
        if ge { for &k in &x.kids{ let mut s=vec![]; let c=cost(r,k,-t,false,&mut s); if c<best.0{best=(c,C::Exp(k));sub=s;} } }
        else { let mut tot=0; let mut s=vec![]; for &k in &x.kids{ tot+=cost(r,k,-t,true,&mut s); if tot>=best.0{break;} } if tot<best.0{best=(tot,C::Exp(usize::MAX));sub=s;} }
    }
    if best.0<BIG { out.push((p,best.1)); out.extend(sub); }
    best.0
}
fn evalb(r:&R,p:usize,m:&HashMap<usize,C>,useb:bool)->i32{
    match m.get(&p){ Some(C::Leaf(i))=>if useb{r.n[p].b[*i]}else{r.n[p].a[*i]},
        Some(C::Exp(k)) if *k!=usize::MAX=>up(evalb(r,*k,m,useb)),
        Some(C::Exp(_))=>r.n[p].kids.iter().map(|&k|up(evalb(r,k,m,useb))).max().unwrap(), _=>0 }
}
// table over thresholds and margins: (delta, cost, allocation) for target m
fn plans(r:&R,m:usize)->Vec<(i32,u64,Vec<(usize,C)>)>{
    let mut ts:Vec<i32>=r.n[0].kids.iter().flat_map(|&k|r.n[k].a.iter().map(|v|up(*v))).collect(); ts.sort(); let (lo,hi)=(ts[0]-20,ts[ts.len()-1]+20);
    let st=((hi-lo)/40).clamp(3,2000); let mut res=vec![];
    for d in [1,5,10,20,40,80,150]{ let mut b=(BIG,vec![]); let mut t=lo;
        while t<=hi{ let mut o=vec![]; let mut c=cost(r,m,-(t+d),false,&mut o);
            for &k in &r.n[0].kids{ if k!=m&&c<b.0{ c+=cost(r,k,-(t-d),true,&mut o);} }
            if c<b.0{b=(c,o);} t+=st; }
        res.push((d,b.0,b.1)); }
    res
}
fn pickmove(r:&R,o:&[(usize,C)],useb:bool)->usize{ let m:HashMap<usize,C>=o.iter().cloned().collect(); let mut b=(i32::MIN,0); for &k in &r.n[0].kids{ let v=up(evalb(r,k,&m,useb)); if v>b.0{b=(v,k);} } b.1 }
fn full(r:&R,p:usize)->i32{*r.n[p].a.last().unwrap()}
fn ci(x:&[f64])->String{ let n=x.len() as f64; let m=x.iter().sum::<f64>()/n; let s=(x.iter().map(|v|(v-m).powi(2)).sum::<f64>()/n/n).sqrt(); format!("{:.2} [{:.2}, {:.2}]",m,m-1.96*s,m+1.96*s)}
fn main(){
    let mut rs:Vec<R>=vec![];
    for f in std::env::args().skip(1){ let mut cur:Option<R>=None; for l in std::fs::read_to_string(f).unwrap().lines(){ let p:Vec<&str>=l.split_whitespace().collect(); match p.get(0){
        Some(&"R")=>cur=Some(R{o:vec![],n:vec![N::default()]}),
        Some(&"O")=>cur.as_mut().unwrap().o.push((p[1].parse().unwrap(),p[2].parse().unwrap(),p.get(3).unwrap_or(&"").to_string())),
        Some(&"N")=>{ let r=cur.as_mut().unwrap(); let par:usize=p[2].parse().unwrap(); let e=p.iter().position(|x|*x=="J").unwrap_or(p.len()); let v:Vec<i32>=p[4..e].iter().map(|x|x.parse().unwrap()).collect(); let h=v.len()/2; let j=if e<p.len(){p[e+1].parse().unwrap()}else{0}; let id=r.n.len(); r.n.push(N{kids:vec![],a:v[..h].to_vec(),b:v[h..].to_vec(),j,uci:p[3].to_string()}); r.n[par].kids.push(id);}
        Some(&"E")=>rs.push(cur.take().unwrap()), _=>{} } } }
    rs.retain(|r|r.n[0].kids.len()>=2);
    println!("roots {} nodes/root {:.0}",rs.len(),rs.iter().map(|r|r.n.len()).sum::<usize>() as f64/rs.len() as f64);
    // s.d. of later change by depth, ordinary root curves
    let mut sd:Vec<Vec<f64>>=vec![vec![];31]; for r in &rs{ let l=r.o.last().unwrap(); if l.1.abs()<1000{ for (d,x) in r.o.iter().enumerate(){ if d<30&&x.0*8<=l.0{ sd[d+1].push(((x.1-l.1) as f64).clamp(-150.0,150.0).powi(2)); } } } }
    println!("sigma {}",sd.iter().enumerate().map(|(i,v)|if i==0{"60".into()}else{format!("{:.0}",(v.iter().sum::<f64>()/v.len().max(1) as f64).sqrt())}).collect::<Vec<_>>().join(" "));
    let judged=|r:&R|->HashMap<String,f64>{ let t=r.n[0].kids.iter().map(|&k|win(r.n[k].j)).fold(0.0,f64::max); r.n[0].kids.iter().map(|&k|(r.n[k].uci.clone(),100.0*(t-win(r.n[k].j)))).collect() };
    let ordmove=|r:&R,n:u64|->(String,u64){ let x=r.o.iter().rev().find(|x|x.0<=n).unwrap_or(&r.o[0]); (x.2.clone(),x.0)};
    let pl:Vec<HashMap<usize,Vec<(i32,u64,Vec<(usize,C)>)>>>=rs.iter().map(|r|r.n[0].kids.iter().map(|&k|(k,plans(r,k))).collect()).collect();
    println!("\nordinary loss by nodes (moves outside the six get the worst of the six)");
    let lossof=|r:&R,u:&str|->f64{ let j=judged(r); *j.get(u).unwrap_or(&j.values().cloned().fold(0.0,f64::max)) };
    for n in [1000u64,2000,4000,8000,16000,25000,32000,50000,64000,100000,200000,400000,1000000]{ println!("  {n:8} {}",ci(&rs.iter().map(|r|lossof(r,&ordmove(r,n).0)).collect::<Vec<_>>())); }
    for n in [100000u64,1000000]{
        println!("\n== target: as good as ordinary {n}; cost as % of it, failures count 100");
        let (mut c1,mut c2,mut c3,mut c4,mut hard,mut h2,mut h3,mut wr)=(vec![],vec![],vec![],vec![],vec![],vec![],vec![],vec![]);
        let mut rng=Rng(5);
        for (r,pl) in rs.iter().zip(&pl){ let j=judged(r); let lim=lossof(r,&ordmove(r,n).0); let good=|k:usize|j[&r.n[k].uci]<=lim+1e-9; let pc=|c:u64|100.0*(c.min(n) as f64)/n as f64;
            let bestc=r.n[0].kids.iter().filter(|&&k|good(k)).map(|k|pl[k][0].1).min().unwrap_or(n);
            c1.push(pc(bestc));
            let os=r.o.iter().find(|x|j.get(&x.2).map_or(false,|l|*l<=lim+1e-9)).map_or(n,|x|x.0); c2.push(pc(os));
            let bad:Vec<usize>=r.n[0].kids.iter().cloned().filter(|&k|!good(k)).collect(); if !bad.is_empty(){ wr.push(bad.iter().map(|k|pc(pl[k][0].1)).sum::<f64>()/bad.len() as f64); }
            // random order, stopped by the same hindsight; and best-first order
            for mode in 0..2{ let reps=if mode==0{20}else{1}; let mut s=0.0; for _ in 0..reps{
                let mut al:HashMap<usize,C>=r.n[0].kids.iter().map(|&k|(k,C::Leaf(0))).collect(); let mut lv:Vec<usize>=r.n[0].kids.clone(); let mut c=500*lv.len() as u64;
                loop{ let o:Vec<(usize,C)>=al.iter().map(|x|(*x.0,*x.1)).collect(); let m=pickmove(r,&o,false); if good(m)||c>=n||lv.is_empty(){break;}
                    let li=if mode==0{rng.below(lv.len())}else{ let mut p=m; while let Some(C::Exp(_))=al.get(&p){ p=*r.n[p].kids.iter().max_by_key(|&&k|up(evalb(r,k,&al,false))).unwrap(); } match lv.iter().position(|x|*x==p){Some(i)=>i,None=>rng.below(lv.len())} };
                    let p=lv[li]; let i=match al[&p]{C::Leaf(i)=>i,_=>0}; let can=i+1<r.n[p].a.len(); let exp=!r.n[p].kids.is_empty()&&(rng.below(2)==0||!can);
                    if exp{ al.insert(p,C::Exp(usize::MAX)); lv.swap_remove(li); for &k in &r.n[p].kids{al.insert(k,C::Leaf(0));lv.push(k);c+=500;} } else if can { al.insert(p,C::Leaf(i+1)); c+=GRID[i+1]-GRID[i]; } else {lv.swap_remove(li);} }
                let o:Vec<(usize,C)>=al.iter().map(|x|(*x.0,*x.1)).collect(); s+=if good(pickmove(r,&o,false)){pc(c)}else{100.0}; } if mode==0{c3.push(s/reps as f64)}else{c4.push(s)} }
            if os>n/8{ hard.push(*c1.last().unwrap()); h2.push(pc(os)); h3.push(*c3.last().unwrap()); }
        }
        println!("perfect spending        {}\nordinary, perfect stop  {}\nrandom order, same stop {}\nbest-first, same stop   {}\ncost to 'prove' a worse move {}",ci(&c1),ci(&c2),ci(&c3),ci(&c4),ci(&wr));
        println!("roots where ordinary needs over an eighth ({}): perfect {} | ordinary stop {} | random {}",hard.len(),ci(&hard),ci(&h2),ci(&h3));
        println!("transfer: plan from A with the widest margin within the budget; move by A and by repeated searches B");
        for c in [3000u64,6000,12500,25000,50000,100000,250000]{ let (mut la,mut lb,mut lw,mut hit,mut hw,mut feas)=(vec![],vec![],vec![],vec![],vec![],vec![]);
            for (r,pl) in rs.iter().zip(&pl){ let lim=lossof(r,&ordmove(r,n).0); let j=judged(r); let g:Vec<usize>=r.n[0].kids.iter().cloned().filter(|&k|j[&r.n[k].uci]<=lim+1e-9).collect();
                let get=|set:&[usize]|{ let mut b:Option<(i32,u64,&Vec<(usize,C)>,usize)>=None; for &k in set{ for p in &pl[&k]{ if p.1<=c&&b.as_ref().map_or(true,|x|p.0>x.0||(p.0==x.0&&p.1<x.1)){b=Some((p.0,p.1,&p.2,k));} } } b.map(|b|(pickmove(r,b.2,false),pickmove(r,b.2,true),b.3)) };
                let fall=lossof(r,&ordmove(r,c).0); let l=|k:usize|j[&r.n[k].uci];
                match get(&g){Some((a,b,m))=>{la.push(l(a));lb.push(l(b));hit.push(100.0*(b==m) as i32 as f64);feas.push(100.0)},None=>{la.push(fall);lb.push(fall);feas.push(0.0)}}
                let bad:Vec<usize>=r.n[0].kids.iter().cloned().filter(|k|!g.contains(k)).collect(); if !bad.is_empty(){ let k=bad[rng.below(bad.len())]; if let Some((_,b,m))=get(&[k]){lw.push(l(b));hw.push(100.0*(b==m) as i32 as f64);} } }
            println!("  budget {c:7}: loss on A {} | on B {} | target kept {} | plan found {} | WRONG target: loss {} kept {}",ci(&la),ci(&lb),ci(&hit),ci(&feas),ci(&lw),ci(&hw)); }
    }
    println!("\nno knowledge of where: the six moves with equal shares, by A and by B");
    for (g,b) in GRID.iter().enumerate(){ let f=|useb:bool|ci(&rs.iter().map(|r|{ let o:Vec<(usize,C)>=r.n[0].kids.iter().map(|&k|(k,C::Leaf(g.min(r.n[k].a.len()-1)))).collect(); lossof(r,&r.n[pickmove(r,&o,useb)].uci) }).collect::<Vec<_>>()); println!("  total {:7}: A {} B {}",6*b,f(false),f(true)); }
    let _=full;
}
