// Refresh cache with W boards per slot: rows per refresh. Update the nearest board; if it is more than T rows away, keep it and overwrite the least recently used one instead.
use std::{env,fs};
type B=[u64;12];
fn d(a:&B,b:&B)->u32{a.iter().zip(b).map(|(x,y)|(x^y).count_ones()).sum()}
fn main(){for f in env::args().skip(1){let b=fs::read(&f).unwrap();
 let v:Vec<u32>=b.chunks_exact(4).map(|q|u32::from_le_bytes([q[0],q[1],q[2],q[3]])).collect();
 for (w,t) in [(1usize,99u32),(2,2),(2,4),(2,6),(4,2),(4,4),(4,6)]{
  let mut real=vec![[0u64;12];256];let mut c=vec![vec![([0u64;12],0u64);w];256];
  let(mut n,mut rows,mut ev,mut k,mut i)=(0u64,0u64,0u64,0u64,0usize);
  while i<v.len(){match v[i]>>30{3=>{ev+=1;i+=1}
   2=>{let e=(v[i]&0xffff) as usize;i+=1;while i<v.len()&&v[i]>>30==1{let r=(v[i]&0xfffffff) as usize%768;real[e][r/64]^=1<<(r%64);i+=1}
    k+=1;n+=1;let g=real[e];let (mut bi,mut bd)=(0,u32::MAX);for (j,x) in c[e].iter().enumerate(){let q=d(&x.0,&g);if q<bd{bd=q;bi=j}}
    rows+=bd as u64;if bd>t{bi=(0..w).min_by_key(|&j|c[e][j].1).unwrap();}c[e][bi]=(g,k);}
   _=>i+=1}}
  println!("{f} ways {w} keep-if>{t}: rows/refresh {:.2} rows/eval {:.3}",rows as f64/n as f64,rows as f64/ev as f64);
 }}}
