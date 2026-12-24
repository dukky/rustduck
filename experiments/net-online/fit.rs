use std::collections::*;
const F:usize=768; const D:usize=F+2;
struct R{g:u16,m:u16,k:u8,depth:i8,bound:u8,tac:bool,key:u64,raw:f32,corr:f32,frozen:f32,y:f32,x:Vec<i8>}
fn load(p:&str,v:&mut Vec<R>){let b=std::fs::read(p).unwrap();for c in b.chunks_exact(800){let u=|i:usize|u16::from_le_bytes([c[i],c[i+1]]);let s=|i:usize|u(i) as i16 as f32;
 v.push(R{g:u(0),m:u(2),k:c[4],depth:c[6] as i8,bound:c[7],tac:c[8]!=0,key:u64::from_le_bytes(c[12..20].try_into().unwrap()),raw:s(20),corr:s(22),frozen:s(24),y:s(26),x:c[32..].iter().map(|&b|b as i8).collect()});}}
fn cap(v:f32)->f32{v.clamp(-300.,300.)}
#[derive(Clone)] struct N{a:Vec<f32>,b:Vec<f32>,n:f32}
impl N{fn new()->N{N{a:vec![0.;D*D],b:vec![0.;D],n:0.}}
 fn add(&mut self,rows:&[(&R,f32)]){ // 4 rows at a time
  for ch in rows.chunks(4){let mut z=vec![[0f32;4];D];for(j,(r,t))in ch.iter().enumerate(){for i in 0..F{z[i][j]=r.x[i] as f32;}z[F][j]=30.;z[F+1][j]=r.corr/4.;for i in 0..D{self.b[i]+=z[i][j]*t;}}
   let cols:[Vec<f32>;4]=std::array::from_fn(|j|z.iter().map(|q|q[j]).collect());
   for i in 0..D{let q=z[i];if q==[0.;4]{continue;}let row=&mut self.a[i*D..i*D+i+1];let(c0,c1,c2,c3)=(&cols[0][..i+1],&cols[1][..i+1],&cols[2][..i+1],&cols[3][..i+1]);
    for k in 0..=i{row[k]+=q[0]*c0[k]+q[1]*c1[k]+q[2]*c2[k]+q[3]*c3[k];}}}
  self.n+=rows.len() as f32;}
 fn mix(&mut self,o:&N,s:f32){for(a,b)in self.a.iter_mut().zip(&o.a){*a+=s*b;}for(a,b)in self.b.iter_mut().zip(&o.b){*a+=s*b;}self.n+=s*o.n;}
 // lambda per sample-independent; use: which features on. returns weights (nuisances included at F,F+1)
 fn solve(&self,l:f32,scale:bool)->Vec<f32>{let mut a=self.a.clone();for i in 0..F{a[i*D+i]+=l;}a[F*D+F]+=1.;a[(F+1)*D+F+1]+=if scale{1.}else{1e15};
  for i in 0..D{let(up,rest)=a.split_at_mut(i*D);let ri=&mut rest[..D];for j in 0..i{let rj=&up[j*D..j*D+j+1];let mut s=0f32;let mut acc=[0f32;16];let(cx,cy)=(ri[..j].chunks_exact(16),rj[..j].chunks_exact(16));for(p,q)in cx.remainder().iter().zip(cy.remainder()){s+=p*q;}for(p,q)in cx.zip(cy){for t in 0..16{acc[t]+=p[t]*q[t];}}s+=acc.iter().sum::<f32>();ri[j]=(ri[j]-s)/rj[j];}
   let s:f32=ri[..i].iter().map(|v|v*v).sum();ri[i]=(ri[i]-s).max(1e-3).sqrt();}
  let mut w=self.b.clone();for i in 0..D{let s:f32=(0..i).map(|j|a[i*D+j]*w[j]).sum();w[i]=(w[i]-s)/a[i*D+i];}
  for i in (0..D).rev(){w[i]/=a[i*D+i];let v=w[i];for j in 0..i{w[j]-=a[i*D+j]*v;}}w}}
fn dot(w:&[f32],x:&[i8])->f32{w[..F].iter().zip(x).map(|(a,b)|a**b as f32).sum()}
// [mse all, mse quiet, affine-residual all, affine-residual quiet, tempo-free quiet]
fn score(t:&[&R],p:&[f32])->[f64;5]{let mut o=[0f64;5];for q in 0..2{let(mut n,mut s,mut sx,mut sy,mut sxx,mut sxy,mut syy)=(0f64,0f64,0f64,0f64,0f64,0f64,0f64);
 for(r,p)in t.iter().zip(p){if q==1&&r.tac{continue;}let y=(r.raw+cap(r.y-r.raw)) as f64;let x=*p as f64;let e=y-x;n+=1.;s+=e*e;sx+=x;sy+=y;sxx+=x*x;sxy+=x*y;syy+=y*y;}
 let n1=n.max(1.);o[q]=s/n1;let(cxx,cxy,cyy)=(sxx-sx*sx/n1,sxy-sx*sy/n1,syy-sy*sy/n1);o[2+q]=(cyy-cxy*cxy/cxx.max(1.))/n1;if q==1{let m=(sy-sx)/n1;o[4]=s/n1-m*m;}}o}
fn main(){let a:Vec<String>=std::env::args().collect();let mut v=vec![];for p in &a[1..]{load(p,&mut v);}
 let mut games:BTreeMap<u16,Vec<R>>=BTreeMap::new();for r in v{games.entry(r.g).or_default().push(r);}
 let g:Vec<Vec<R>>=games.into_values().collect();println!("{} games",g.len());
 let names=["small all","small quiet","free d2-4","free d5+","free d2-4 0","free d5+ 0"];const T:usize=6;
 let rows=|rs:&[R],m:u16|->Vec<Vec<(usize,f32)>>{let mut o=vec![vec![];T];for(i,r)in rs.iter().enumerate(){if r.m!=m{continue;}let t=cap(r.y-r.corr);
   match r.k{1=>{o[0].push((i,t));if !r.tac{o[1].push((i,t));}}2|3 if !r.tac=>{let bad=(r.bound==1&&r.y<=r.corr)||(r.bound==2&&r.y>=r.corr);let q=r.k as usize;if !bad{o[q].push((i,t));}o[q+2].push((i,if bad{0.}else{t}));}_=>{}}}o};
 // stats
 {let mut c=[[0f64;4];4];let mut dn=[0u64;2];for r in g.iter().flatten(){let q=&mut c[r.k as usize];q[0]+=1.;if r.tac{q[1]+=1.;}q[2]+=(r.y-r.corr) as f64;if (r.bound==1&&r.y<=r.corr)||(r.bound==2&&r.y>=r.corr){q[3]+=1.;}if r.k==0{dn[(r.depth>0) as usize]+=1;}}
  for k in 0..4{println!("kind {k}: n {} tactical {:.2} mean residual {:.0} bound satisfied {:.2}",c[k][0],c[k][1]/c[k][0],c[k][2]/c[k][0],c[k][3]/c[k][0]);}{let q:Vec<&R>=g.iter().flatten().filter(|r|r.k==0).collect();for tac in [false,true]{let z:Vec<_>=q.iter().filter(|r|r.tac==tac).collect();let n=z.len() as f32;let m=z.iter().map(|r|r.y-r.raw).sum::<f32>()/n;let s=z.iter().map(|r|cap(r.y-r.raw).powi(2)).sum::<f32>()/n;let xy:f32=z.iter().map(|r|r.raw*(r.y-r.raw-m).clamp(-300.,300.)).sum();let xx:f32=z.iter().map(|r|r.raw*r.raw).sum();println!("test tactical {tac}: n {n} mean residual {m:.0} mse {s:.0} rms raw {:.0} slope {:.3}",(xx/n).sqrt(),xy/xx);}}println!("test nodes qs/main {dn:?}");}
 let w_out=std::env::var("WOUT").ok();
 let next=std::sync::atomic::AtomicUsize::new(0);let sums=std::sync::Mutex::new(vec![None;g.len()]);
 std::thread::scope(|s|{for _ in 0..2{s.spawn(||loop{let i=next.fetch_add(1,std::sync::atomic::Ordering::SeqCst);if i>=g.len(){break;}let mut per:Vec<N>=(0..T).map(|_|N::new()).collect();let mx=g[i].iter().map(|r|r.m).max().unwrap();for m in 0..=mx{for(t,q)in rows(&g[i],m).iter().enumerate(){per[t].add(&q.iter().map(|&(j,t)|(&g[i][j],t)).collect::<Vec<_>>());}}sums.lock().unwrap()[i]=Some(per);});}});
 let sums:Vec<Vec<N>>=sums.into_inner().unwrap().into_iter().map(|x|x.unwrap()).collect();
 if let Some(p)=w_out{let mut n=N::new();for q in &sums{n.mix(&q[1],1.);}let w=n.solve(1e7,false);println!("{} labels, rms w {:.3} max {:.2}",n.n,(w[..F].iter().map(|v|v*v).sum::<f32>()/F as f32).sqrt(),w[..F].iter().fold(0f32,|a,b|a.max(b.abs())));std::fs::write(p,w[..F].iter().flat_map(|v|v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();return;}
 let res=std::sync::Mutex::new(BTreeMap::<String,Vec<(usize,[f64;5],[f64;5])>>::new());let next=std::sync::atomic::AtomicUsize::new(0);
 std::thread::scope(|s|{for _ in 0..2{s.spawn(||loop{let i=next.fetch_add(1,std::sync::atomic::Ordering::SeqCst);if i>=g.len(){break;}let rs=&g[i];
  let mx=rs.iter().map(|r|r.m).max().unwrap();
  let mut gen=vec![];for t in [1usize,3]{let mut n=N::new();for j in 0..g.len(){if j!=i{n.mix(&sums[j][t],1.);}}for l in [1e6f32,1e7,1e8]{gen.push((format!("general {} l{:.0e}",names[t],l),n.solve(l,false)));}}
  let mut acc:Vec<N>=(0..T).map(|_|N::new()).collect();let mut used:HashSet<u64>=HashSet::new();
  for m in 0..=mx{
   if m>0{let t:Vec<&R>=rs.iter().filter(|r|r.k==0&&r.m==m&&!used.contains(&r.key)).collect();if t.len()>100{
    let raw:Vec<f32>=t.iter().map(|r|r.raw).collect();let c:Vec<f32>=t.iter().map(|r|r.corr).collect();let base=score(&t,&raw);let mut out:Vec<(String,[f64;5])>=vec![];
    out.push(("corr live".into(),score(&t,&c)));out.push(("corr at start".into(),score(&t,&t.iter().map(|r|r.frozen).collect::<Vec<_>>())));
    for s in [0.05f32,0.1,0.2]{out.push((format!("corr * {}",1.+s),score(&t,&c.iter().map(|v|v*(1.+s)).collect::<Vec<_>>())));}
    let ap=|w:&[f32]|t.iter().map(|r|r.corr+dot(w,&r.x)).collect::<Vec<f32>>();
    for(n,w)in &gen{out.push((n.clone(),score(&t,&ap(w))));}
    for k in 0..T{for l in [3e5f32,1e6,3e6,1e7,3e7]{let w=acc[k].solve(l,false);out.push((format!("own {} l{:.0e}",names[k],l),score(&t,&ap(&w))));}}
    for k in [0usize,1,3]{let w=acc[k].solve(3e6,true);let p:Vec<f32>=t.iter().map(|r|r.corr*(1.+w[F+1]/4.)+dot(&w,&r.x)).collect();out.push((format!("own+scale {} l3e6",names[k]),score(&t,&p)));}
    // small quiet + free, own + general prior
    {let mut n=acc[1].clone();n.mix(&acc[3],1.);out.push(("own small quiet + free d5+ l1e6".into(),score(&t,&ap(&n.solve(1e6,false)))));
     let(gw,k)=(&gen[4].1,3);for l in [3e5f32,1e6]{let mut n=acc[k].clone();for i in 0..D{let mut s=0.;for j in 0..F{s+=(if j<=i{n.a[i*D+j]}else{n.a[j*D+i]})*gw[j];}n.b[i]-=s;}let mut w=n.solve(l,false);for j in 0..F{w[j]+=gw[j];}out.push((format!("general + own free d5+ l{l:.0e}"),score(&t,&ap(&w))));}}
    let mut r=res.lock().unwrap();for(n,s)in out{r.entry(n).or_default().push((i,base,s));}}}
   for(t,q)in rows(rs,m).iter().enumerate(){let mut n=N::new();n.add(&q.iter().map(|&(j,t)|(&rs[j],t)).collect::<Vec<_>>());let z=&mut acc[t];for v in z.a.iter_mut(){*v*=0.8;}for v in z.b.iter_mut(){*v*=0.8;}z.mix(&n,1.);}
   for r in rs.iter().filter(|r|r.m==m){used.insert(r.key);}
  }});}});
 println!("change against the raw net, % (+-1.96 se over games)\n{:36} {:>14} {:>14} {:>14} {:>14} {:>14}","","all","quiet","all, affine","quiet, affine","quiet, no tempo");
 for(n,v)in res.into_inner().unwrap(){let mut line=format!("{n:36}");for q in 0..5{let mut per:BTreeMap<usize,Vec<f64>>=BTreeMap::new();for(i,b,s)in &v{per.entry(*i).or_default().push((s[q]/b[q]).ln());}let m:Vec<f64>=per.values().map(|x|x.iter().sum::<f64>()/x.len() as f64).collect();let k=m.len() as f64;let mu=m.iter().sum::<f64>()/k;let sd=(m.iter().map(|x|(x-mu).powi(2)).sum::<f64>()/(k-1.)).sqrt();line+=&format!(" {:>7.1} ±{:>4.1} ",100.*(mu.exp()-1.),196.*sd/k.sqrt());}println!("{line}");}
}
