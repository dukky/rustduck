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

// variants of how to learn from free labels of depth 2-4, error on the next move's test nodes
struct Sgd{w:Vec<f32>,b:f32}
impl Sgd{fn new()->Self{Sgd{w:vec![0.;F],b:0.}}
 // one pass, in blocks of 8 with their mean step
 fn pass(&mut self,rs:&[&R],eta:f32,leak:f32){for r in rs{let e=cap(r.y-r.corr)-dot(&self.w,&r.x)-self.b;let g=eta*e;for(w,&x)in self.w.iter_mut().zip(&r.x){*w+=g*x as f32;}self.b+=0.01*e;}for w in &mut self.w{*w*=leak;}}}
fn main(){let a:Vec<String>=std::env::args().collect();let mut v=vec![];load(&a[1],&mut v);
 let mut games:BTreeMap<u16,Vec<R>>=BTreeMap::new();for r in v{games.entry(r.g).or_default().push(r);}let g:Vec<Vec<R>>=games.into_values().collect();
 let mut res:BTreeMap<String,Vec<(usize,[f64;5],[f64;5])>>=BTreeMap::new();let mut rms:BTreeMap<String,(f64,f64)>=BTreeMap::new();
 for(i,rs)in g.iter().enumerate(){let mx=rs.iter().map(|r|r.m).max().unwrap();let mut used:HashSet<u64>=HashSet::new();
  // (name, samples, fade, lambda)
  let rid=[("ridge 4000 .8 1e7",4000usize,0.8f32,1e7f32,2i8,4i8,false),("ridge 1000 .8 1e7",1000,0.8,1e7,2,4,false),("ridge 1000 .8 3e6",1000,0.8,3e6,2,4,false),("ridge 4000 .95 1e7",4000,0.95,1e7,2,4,false),("ridge 4000 .5 1e7",4000,0.5,1e7,2,4,false),("ridge d3-4 .8 1e7",4000,0.8,1e7,3,4,false),("ridge d2 .8 1e7",4000,0.8,1e7,2,2,false),("ridge exact .8 1e7",4000,0.8,1e7,2,4,true),("ridge 4000 .8 3e7",4000,0.8,3e7,2,4,false)];
  let sg=[("sgd 4000 1e-7 .9",4000usize,1e-7f32,0.9f32),("sgd 4000 1e-7 .8",4000,1e-7,0.8),("sgd 4000 3e-8 .9",4000,3e-8,0.9),("sgd 4000 3e-8 1.",4000,3e-8,1.),("sgd 4000 3e-7 .8",4000,3e-7,0.8),("sgd 1000 1e-7 .9",1000,1e-7,0.9),("sgd 1000 3e-7 .8",1000,3e-7,0.8)];
  let mut n:Vec<N>=rid.iter().map(|_|N::new()).collect();let mut s:Vec<Sgd>=sg.iter().map(|_|Sgd::new()).collect();
  for m in 0..=mx{if m>0{let t:Vec<&R>=rs.iter().filter(|r|r.k==0&&r.m==m&&!used.contains(&r.key)).collect();if t.len()>100{
    let base=score(&t,&t.iter().map(|r|r.raw).collect::<Vec<_>>());
    let mut put=|name:String,d:Vec<f32>|{let e=rms.entry(name.clone()).or_default();e.0+=d.iter().map(|v|(v*v) as f64).sum::<f64>();e.1+=d.len() as f64;let p:Vec<f32>=t.iter().zip(&d).map(|(r,d)|r.corr+d).collect();res.entry(name).or_default().push((i,base,score(&t,&p)));};
    put("corr live".into(),vec![0.;t.len()]);
    for(c,n)in rid.iter().zip(&n){let w=n.solve(c.3,false);let d:Vec<f32>=t.iter().map(|r|dot(&w,&r.x)).collect();if c.0=="ridge 4000 .8 1e7"{for b in [10f32,20.,30.]{put(format!("{} bound {b}",c.0),d.iter().map(|v|v.clamp(-b,b)).collect());}put(format!("{} half",c.0),d.iter().map(|v|v*0.5).collect());
      let q:Vec<f32>=w[..F].iter().map(|v|(v/0.0246).round()*0.0246).collect();put(format!("{} 8 bit",c.0),t.iter().map(|r|dot(&q,&r.x)).collect());}put(c.0.into(),d);}
    for(c,s)in sg.iter().zip(&s){put(c.0.into(),t.iter().map(|r|dot(&s.w,&r.x)).collect());}}}
   let f:Vec<&R>=rs.iter().filter(|r|r.k==2&&r.m==m&&r.y.abs()<1500.).collect();
   for(c,n)in rid.iter().zip(n.iter_mut()){for v in n.a.iter_mut(){*v*=c.2;}for v in n.b.iter_mut(){*v*=c.2;}let q:Vec<(&R,f32)>=f.iter().filter(|r|r.depth>=c.4&&r.depth<=c.5&&(!c.6||r.bound==0)).take(c.1).map(|r|(*r,cap(r.y-r.corr))).collect();n.add(&q);}
   for(c,s)in sg.iter().zip(s.iter_mut()){s.pass(&f[..c.1.min(f.len())],c.2,c.3);}
   for r in rs.iter().filter(|r|r.m==m){used.insert(r.key);}
  }}
 println!("{:36} {:>14} {:>14} {:>14} {:>14} {:>14}  rms cp","","all","quiet","all, affine","quiet, affine","quiet, no tempo");
 for(n,v)in res{let mut line=format!("{n:36}");for q in 0..5{let mut per:BTreeMap<usize,Vec<f64>>=BTreeMap::new();for(i,b,s)in &v{per.entry(*i).or_default().push((s[q]/b[q]).ln());}let m:Vec<f64>=per.values().map(|x|x.iter().sum::<f64>()/x.len() as f64).collect();let k=m.len() as f64;let mu=m.iter().sum::<f64>()/k;let sd=(m.iter().map(|x|(x-mu).powi(2)).sum::<f64>()/(k-1.)).sqrt();line+=&format!(" {:>7.1} ±{:>4.1} ",100.*(mu.exp()-1.),196.*sd/k.sqrt());}let r=rms[&n];println!("{line} {:.1}",(r.0/r.1).sqrt());}
}
