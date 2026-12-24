// Set-associative LRU simulation of the row lines, with PAD rows between weight sets.
use std::{env,fs};
struct C{sets:usize,ways:usize,t:Vec<u64>}
impl C{fn new(kb:usize,ways:usize,full:usize)->C{let sets=kb*1024/64/full;C{sets,ways,t:vec![u64::MAX;sets*ways]}}
 #[inline] fn hit(&mut self,l:u64)->bool{let s=(l as usize%self.sets)*self.ways;let w=&mut self.t[s..s+self.ways];
  match w.iter().position(|&x|x==l){Some(p)=>{w[..=p].rotate_right(1);true}None=>{w.rotate_right(1);w[0]=l;false}}}}
fn main(){let a:Vec<String>=env::args().collect();let pads:Vec<u64>=a[1].split(',').map(|x|x.parse().unwrap()).collect();
 println!("line misses per eval: Zen5 L2 1MB 16w (all / 8 ways left), Broadwell L2 256K 8w (all / 4 left), Zen5 L1 48K 12w");
 for f in &a[2..]{let b=fs::read(f).unwrap();
 for &p in &pads{
  let mut c=[C::new(1024,16,16),C::new(1024,8,16),C::new(256,8,8),C::new(256,4,8),C::new(48,12,12)];let mut m=[0u64;5];let mut ev=0u64;
  for q in b.chunks_exact(4).take(8_000_000){let x=u32::from_le_bytes([q[0],q[1],q[2],q[3]]);match x>>30{3=>ev+=1,2=>{},_=>{
   let r=(x&0xfffffff) as u64;let l0=(r+r/768*p)*24;
   for l in l0..l0+24{for i in 0..5{if !c[i].hit(l){m[i]+=1}}}}}}
  println!("{f} pad {p:3}: {:?}",m.map(|x|(x as f64/ev as f64*100.).round()/100.));
 }}}
