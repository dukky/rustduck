// Row trace -> per-eval counts and LRU misses (exact stack distances, Fenwick tree).
use std::{collections::{HashMap,HashSet},env,fs};
struct Lru{pos:Vec<u32>,bit:Vec<i32>,t:usize}
impl Lru{fn new(keys:usize,n:usize)->Self{Lru{pos:vec![0;keys],bit:vec![0;n+2],t:0}}
 fn add(&mut self,mut i:usize,v:i32){while i<self.bit.len(){self.bit[i]+=v;i+=i&i.wrapping_neg();}}
 fn sum(&self,mut i:usize)->i64{let mut s=0;while i>0{s+=self.bit[i] as i64;i&=i-1;}s}
 fn touch(&mut self,k:usize)->u64{self.t+=1;let p=self.pos[k] as usize;let t=self.t;let d=if p==0{u64::MAX}else{let d=(self.sum(t-1)-self.sum(p)) as u64;self.add(p,-1);d};self.add(t,1);self.pos[k]=t as u32;d}}
fn main(){for f in env::args().skip(1){
 let b=fs::read(&f).unwrap();let v:Vec<u32>=b.chunks_exact(4).map(|c|u32::from_le_bytes([c[0],c[1],c[2],c[3]])).collect();
 let n=v.len();let caps=[340u64,680,1365,2730,5461,10922,21845];let pc=[16u64,24,32,38];
 let mut rows=Lru::new(64*768,n);let mut pages=Lru::new(64,n);let mut ents=Lru::new(256,n);
 let (mut m,mut mp)=([0u64;7],[0u64;4]);let(mut upd,mut refr,mut rrow,mut ev)=(0u64,0u64,0u64,0u64);
 let mut em=[0u64;4];let ec=[8u64,16,32,64];let mut mr=[0u64;7];
 let mut win:HashSet<u32>=HashSet::new();let mut wr:HashSet<u32>=HashSet::new();let(mut sb,mut sr,mut nw)=(0u64,0u64,0u64);
 let mut blk:HashMap<u32,u64>=HashMap::new();
 for &x in &v{match x>>30{
  3=>{ev+=1;if ev%1000==0{sb+=win.len() as u64;sr+=wr.len() as u64;nw+=1;win.clear();wr.clear();}}
  2=>{refr+=1;let d=ents.touch((x&0xffff) as usize);for i in 0..4{if d>=ec[i]{em[i]+=1}}}
  k=>{let r=x&0xfffffff;let is_r=k==1;if is_r{rrow+=1}else{upd+=1}
   let d=rows.touch(r as usize);for i in 0..7{if d>=caps[i]{m[i]+=1;if is_r{mr[i]+=1}}}
   let d=pages.touch((r as usize)*1536>>21);for i in 0..4{if d>=pc[i]{mp[i]+=1}}
   win.insert(r/768);wr.insert(r);*blk.entry(r/768).or_default()+=1;}
 }}
 let e=ev as f64;let mut s:Vec<u64>=blk.values().copied().collect();s.sort_by(|a,b|b.cmp(a));let tot:u64=s.iter().sum();
 let ent:f64=-s.iter().map(|&c|{let p=c as f64/tot as f64;p*p.ln()}).sum::<f64>();
 println!("{f}: evals {ev} update rows/e {:.3} refreshes/e {:.4} refresh rows/e {:.4}",upd as f64/e,refr as f64/e,rrow as f64/e);
 println!("  per 1000 evals: sets {:.2} rows {:.0}; effective sets overall {:.1}",sb as f64/nw as f64,sr as f64/nw as f64,ent.exp());
 println!("  row misses/eval at LRU 0.5,1,2,4,8,16,32 MB: {:?}",m.map(|x|(x as f64/e*1e4).round()/1e4));
 println!("  of them in refreshes                       : {:?}",mr.map(|x|(x as f64/e*1e4).round()/1e4));
 println!("  2MB page misses/eval at 16,24,32,38: {:?}; refresh entries at LRU 8,16,32,64: {:?}",mp.map(|x|(x as f64/e*1e4).round()/1e4),em.map(|x|(x as f64/e*1e5).round()/1e5));
}}
