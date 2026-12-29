//! teacher_gate.rs: the threat net against the shipped one as teachers, on the positions and by the method of docs/rescore-1226.md (`rn.rs` there):
//! judge B = release 1.0 at 1M nodes; its scale from the results; the candidates' scales and weights from one half, errors from the other.
//! Run in the study's folder: teacher_gate OLD.i16 NEW.i16 (scores of rec-all.bin by both scoring engines, White's view, net units).
use std::collections::HashMap;
const SRC:[&str;6]=["pool8","ci9","d20","g19","lc0","mar"];
#[derive(Clone)]struct P{src:usize,x:[f64;3],r:f64,a:f64,b:f64,s0:f64,fold:usize}
fn sg(x:f64)->f64{1./(1.+(-x).exp())}
fn fitr(xy:&[(f64,f64)])->f64{let mut k=1.;for _ in 0..40{let(mut g,mut h)=(0.,0.);for &(x,y) in xy{let p=sg(k*x);g+=(y-p)*x;h+=p*(1.-p)*x*x}k+=g/h;}k}
struct Rng(u64);impl Rng{fn n(&mut self)->u64{self.0^=self.0<<13;self.0^=self.0>>7;self.0^=self.0<<17;self.0}}
/// Nelder-Mead
fn nm(f:&dyn Fn(&[f64])->f64,x0:&[f64])->Vec<f64>{let n=x0.len();let mut s:Vec<(f64,Vec<f64>)>=vec![(f(x0),x0.to_vec())];for i in 0..n{let mut y=x0.to_vec();y[i]+=0.2;s.push((f(&y),y))}
 for _ in 0..(80*n){s.sort_by(|a,b|a.0.total_cmp(&b.0));if s[n].0-s[0].0<1e-11{break}let c:Vec<f64>=(0..n).map(|j|s[..n].iter().map(|v|v.1[j]).sum::<f64>()/n as f64).collect();
  let at=|t:f64|->Vec<f64>{(0..n).map(|j|c[j]+t*(s[n].1[j]-c[j])).collect()};let r=at(-1.);let fr=f(&r);
  if fr<s[0].0{let e=at(-2.);let fe=f(&e);s[n]=if fe<fr{(fe,e)}else{(fr,r)}}else if fr<s[n-1].0{s[n]=(fr,r)}else{let k=at(0.5);let fk=f(&k);if fk<s[n].0{s[n]=(fk,k)}else{let b=s[0].1.clone();for v in s.iter_mut().skip(1){for j in 0..n{v.1[j]=b[j]+0.5*(v.1[j]-b[j])}v.0=f(&v.1)}}}}
 s.sort_by(|a,b|a.0.total_cmp(&b.0));s[0].1.clone()}
/// models on (stored, candidate c)
#[derive(Clone,Copy)]enum M{One(usize),Mix(usize),Mix1(usize),Fix(usize,f64)}
fn pr(m:M,t:&[f64],p:&P)->f64{let q=|c:usize,k:f64|sg(k*p.x[c]/400.);match m{M::One(c)=>q(c,t[0]),M::Mix(c)=>(1.-t[0])*q(0,t[1])+t[0]*q(c,t[2]),M::Mix1(c)=>(1.-t[0])*q(0,1.)+t[0]*q(c,t[1]),M::Fix(c,w)=>(1.-w)*q(0,1.)+w*q(c,t[0])}}
fn x0(m:M)->Vec<f64>{match m{M::One(_)=>vec![1.],M::Fix(..)=>vec![1.],M::Mix(_)=>vec![0.4,1.,1.],M::Mix1(_)=>vec![0.4,1.]}}
/// cross-fitted losses; judge 0=A 1=B 2=result
fn cf(m:M,v:&[&P],j:usize)->(Vec<f64>,Vec<f64>){let l=|t:&[f64],p:&P|{let q=pr(m,t,p);match j{0=>(q-p.a).powi(2),1=>(q-p.b).powi(2),_=>{let q=q.clamp(1e-6,1.-1e-6);-(p.r*q.ln()+(1.-p.r)*(1.-q).ln())}}};
 let mut o=vec![0.;v.len()];let mut av=vec![0.;x0(m).len()];for fo in 0..2{let tr:Vec<&P>=v.iter().filter(|p|p.fold!=fo).cloned().collect();let t=nm(&|t|tr.iter().map(|p|l(t,p)).sum::<f64>()/tr.len() as f64,&x0(m));for(i,p) in v.iter().enumerate(){if p.fold==fo{o[i]=l(&t,p)}}for i in 0..t.len(){av[i]+=t[i]/2.}}(o,av)}
fn boot(e0:&[f64],e1:&[f64])->(f64,f64,f64){let n=e0.len();let(a,b)=(e0.iter().sum::<f64>(),e1.iter().sum::<f64>());let mut r=Rng(88172645463325252);let mut v:Vec<f64>=(0..600).map(|_|{let(mut a,mut b)=(0.,0.);for _ in 0..n{let i=(r.n()%n as u64) as usize;a+=e0[i];b+=e1[i]}b/a-1.}).collect();v.sort_by(|a,b|a.total_cmp(b));(100.*(b/a-1.),100.*v[15],100.*v[584])}
fn deep(fs:&[String])->HashMap<String,f64>{let mut h=HashMap::new();for f in fs{if let Ok(s)=std::fs::read_to_string(f){for l in s.lines(){let t:Vec<&str>=l.split(' ').collect();if t.len()<4||t[1]=="none"{continue}let x:f64=t[2].parse().unwrap();h.insert(t[0].into(),2.*if t[1]=="mate"{x.signum()*3e4}else{x});}}}h}
fn main(){let mut all:Vec<P>=vec![];let dp:Vec<Vec<i16>>=std::env::args().skip(1).map(|n|std::fs::read(n).unwrap().chunks_exact(2).map(|c|i16::from_le_bytes([c[0],c[1]])).collect()).collect();let mut off=0;
for(si,f) in SRC.iter().enumerate(){let b=deep(&[format!("B-{f}.deep")]);let t=std::fs::read_to_string(format!("big-{f}.fen")).unwrap();let ran:std::collections::HashSet<String>=std::fs::read_to_string(format!("out-{f}.txt")).unwrap().lines().map(|l|l.split(' ').next().unwrap().into()).collect();
 for(i,l) in t.lines().enumerate(){let t:Vec<&str>=l.split('\t').collect();if i<16||!ran.contains(t[0]){continue}let s:f64=t[2].parse().unwrap();
  all.push(P{src:si,x:[s,dp[0][off+i] as f64,dp[1][off+i] as f64],r:t[3].parse::<f64>().unwrap()/2.,a:0.,b:b.get(t[0]).copied().unwrap_or(f64::NAN),s0:s,fold:i&1})}
 off+=t.lines().count()}
assert!(dp.iter().all(|d|d.len()==off));
for kind in 0..2{let is=|p:&P|(p.src>=4)==(kind==1);let v:Vec<&P>=all.iter().filter(|p|is(p)&&p.b.is_finite()).collect();
 let k=fitr(&v.iter().map(|p|(p.b.clamp(-8000.,8000.)/400.,p.r)).collect::<Vec<_>>())/fitr(&v.iter().map(|p|(p.x[0]/400.,p.r)).collect::<Vec<_>>());println!("kind {kind} judge B n={} scale {k:.3}",v.len());
 for p in all.iter_mut(){if (p.src>=4)==(kind==1){p.b=sg(k*p.b/400.)}}}
let mean=|e:&[f64]|e.iter().sum::<f64>()/e.len() as f64;let f=|x:(f64,f64,f64)|format!("{:+.1}% [{:+.1}, {:+.1}]",x.0,x.1,x.2);
let rm=|a:&[f64],b:&[f64]|{let(x,lo,hi)=boot(a,b);let q=|v:f64|100.*((1.+v/100.).sqrt()-1.);f((q(x),q(lo),q(hi)))};
for(name,ss,w) in [("OWN",vec![0,1,2,3],0.4),("LC0",vec![4,5],0.15),("pool8",vec![0],0.4),("ci9",vec![1],0.4),("d20",vec![2],0.4),("g19 held out",vec![3],0.4),("lc0 2024",vec![4],0.15),("lc0 March held out",vec![5],0.15)]{
 let v:Vec<&P>=all.iter().filter(|p|ss.contains(&p.src)&&p.b.is_finite()).collect();let r=|m:M|{let(e,t)=cf(m,&v,1);(mean(&e).sqrt(),e,t)};
 let(s0,es,_)=r(M::One(0));println!("\n{name}, n={}: stored rmse {s0:.4}",v.len());let raw:Vec<f64>=v.iter().map(|p|(sg(p.x[0]/400.)-p.b).powi(2)).collect();
 for(n,mk) in [("alone",&(|c|M::One(c)) as &dyn Fn(usize)->M),("blend, fixed weight",&|c|M::Fix(c,w)),("blend, free weight",&|c|M::Mix1(c))]{let(a,ea,ta)=r(mk(1));let(b,eb,tb)=r(mk(2));
  println!("  {n:20} old {a:.4} {ta:.3?}  new {b:.4} {tb:.3?}  new against old, rmse {}, squared {}{}",rm(&ea,&eb),f(boot(&ea,&eb)),if n=="alone"{String::new()}else{format!("; squared against stored unscaled: old {} new {}",f(boot(&raw,&ea)),f(boot(&raw,&eb)))})}
 let _=es;}
println!("\nNot part of the gate, all positions, scales fitted on the other half:");
for(name,ss) in [("OWN",vec![0,1,2,3]),("g19 held out",vec![3]),("LC0",vec![4,5]),("lc0 March held out",vec![5])]{let v:Vec<&P>=all.iter().filter(|p|ss.contains(&p.src)).collect();
 let(a,b)=(cf(M::One(1),&v,2).0,cf(M::One(2),&v,2).0);println!("  {name}, n={}: log loss against results old {:.5} new {:.5}, {}",v.len(),mean(&a),mean(&b),f(boot(&a,&b)));
 let w:Vec<P>=v.iter().map(|p|{let mut q=(*p).clone();q.b=sg(p.x[0]/400.);q}).collect();let w:Vec<&P>=w.iter().collect();
 let(a,b)=(cf(M::One(1),&w,1).0,cf(M::One(2),&w,1).0);println!("  {name}: rmse against the stored score old {:.4} new {:.4}, {}",mean(&a).sqrt(),mean(&b).sqrt(),rm(&a,&b))}
}
