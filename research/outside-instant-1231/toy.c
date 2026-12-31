// toy.c: does it pay to check the leaf a verdict rests on? See registered.txt. cc -O2 -o /tmp/toy toy.c -lm
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <math.h>
#include <string.h>
typedef uint64_t u64;
static int B=8,T=11,K=2,A=2,R=8,MODE=0; static double TEMPO=0;
static u64 mix(u64 x){x^=x>>30;x*=0xbf58476d1ce4e5b9ULL;x^=x>>27;x*=0x94d049bb133111ebULL;return x^(x>>31);}
static double unif(u64 h){return ((h>>11)+0.5)/9007199254740992.0;}
static double gauss(u64 h){return sqrt(-2*log(unif(mix(h+1))))*cos(6.283185307179586*unif(mix(h+2)));}
static u64 child(u64 k,int i){return mix(k*31+i*0x9E3779B97F4A7C15ULL+7);}
// S: value for the side to move. After a move of gain g the child has -(S+g)
static double truth(u64 k,double S,int left,double a,double b){
  if(!left)return S; double g[16];int o[16];
  for(int i=0;i<B;i++){g[i]=gauss(child(k,i));o[i]=i;}
  for(int i=1;i<B;i++){int x=o[i],j=i;while(j&&g[o[j-1]]<g[x]){o[j]=o[j-1];j--;}o[j]=x;}
  double best=-1e9; for(int i=0;i<B;i++){double v=-truth(child(k,o[i]),-(S+g[o[i]]),left-1,-b,-a); if(v>best)best=v; if(v>a)a=v; if(a>=b)break;}
  return best;}
#define HN (1<<22)
typedef struct{u64 k;float v;int d;char f;}E; static E*tt; static u64 gen;
typedef struct{u64 k;double S;int ply;double v;}Leaf;
typedef struct{u64 k,g;double v;}O; static O*ov; // searched leaves
static long nodes,anodes; static int inaudit; static u64 rng;
static Leaf seen; static long nseen;
static double*over(u64 k){u64 i=k&(HN-1);while(ov[i].g==gen){if(ov[i].k==k)return &ov[i].v;i=(i+1)&(HN-1);}return 0;}
static void setover(u64 k,double v){u64 i=k&(HN-1);while(ov[i].g==gen&&ov[i].k!=k)i=(i+1)&(HN-1);ov[i].k=k;ov[i].g=gen;ov[i].v=v;}
static double plain(u64 k,double S,int left,double a,double b){ // full value below an audited leaf
  nodes++;anodes++; if(!left)return S+TEMPO; double g[16];int o[16];
  for(int i=0;i<B;i++){g[i]=gauss(child(k,i));o[i]=i;}
  for(int i=1;i<B;i++){int x=o[i],j=i;while(j&&g[o[j-1]]<g[x]){o[j]=o[j-1];j--;}o[j]=x;}
  double best=-1e9; for(int i=0;i<B;i++){double v=-plain(child(k,o[i]),-(S+g[o[i]]),left-1,-b,-a); if(v>best)best=v; if(v>a)a=v; if(a>=b)break;}
  return best;}
static double nw(u64 k,double S,int left,int ply,double b,Leaf*L){ // is the value >= b ? fail-soft, L = the leaf handed up
  nodes++;
  if(!left){double*p=over(k); double v=p?*p:S+TEMPO; L->k=k;L->S=S;L->ply=ply;L->v=v; if(!p){nseen++; if((rng=mix(rng+1))%nseen==0)seen=*L;} return v;}
  double g[16];int o[16]; for(int i=0;i<B;i++){g[i]=gauss(child(k,i));o[i]=i;}
  for(int i=1;i<B;i++){int x=o[i],j=i;while(j&&g[o[j-1]]<g[x]){o[j]=o[j-1];j--;}o[j]=x;}
  double best; int tries=0; long ns0=nseen;Leaf sv=seen; 
  for(;;){ best=-1e9; nseen=0; Leaf l;
    for(int i=0;i<B;i++){double v=-nw(child(k,o[i]),-(S+g[o[i]]),left-1,ply+1,-b,&l); if(v>best){best=v;*L=l;} if(best>=b)break;}
    if(!MODE||left<K||tries>=R)break;
    Leaf t=*L; if(MODE==1){ if(over(t.k))break; } else { if(!nseen)break; t=seen; }
    int left2=A; if(t.ply+left2>T)left2=T-t.ply; double w=plain(t.k,t.S,left2,-1e9,1e9); setover(t.k,w); tries++;
    if(MODE==2&&tries>=1)break; }
  if(ns0+nseen>0){ if(nseen&&(rng=mix(rng+1))%(ns0+nseen)<(u64)nseen){} else seen=sv; nseen+=ns0; }
  return best;}
static int rootmove(u64 k,int d){ // zero-window over the root moves
  double g[16];int o[16]; for(int i=0;i<B;i++){g[i]=gauss(child(k,i));o[i]=i;}
  for(int i=1;i<B;i++){int x=o[i],j=i;while(j&&g[o[j-1]]<g[x]){o[j]=o[j-1];j--;}o[j]=x;}
  // value of the first move by bisection on the verdict, then the others against it
  double lo=-12,hi=12; Leaf l; int bm=o[0]; double best=0;
  #define VAL(m) ({double L0=lo,H0=hi; while(H0-L0>0.02){double md=(L0+H0)/2; double v=-nw(child(k,m),-g[m],d-1,1,-md+1e-9,&l); if(v>=md)L0=v>md?v:md; else H0=v; if(L0>H0)H0=L0;} (L0+H0)/2;})
  best=VAL(bm); for(int i=1;i<B;i++){double v=-nw(child(k,o[i]),-g[o[i]],d-1,1,-(best+0.02)+1e-9,&l); if(v>=best+0.02){bm=o[i];best=VAL(bm);} }
  return bm;}
int main(int c,char**v){int n=atoi(v[1]),d0=atoi(v[2]);u64 seed=strtoull(v[3],0,10); if(c>4)TEMPO=atof(v[4]); if(c>5)A=atoi(v[5]); if(c>6)K=atoi(v[6]);
  ov=calloc(HN,sizeof(O)); 
  for(int t=0;t<n;t++){u64 k=mix(seed*1000003+t); double tv[16],bv=-1e9; for(int i=0;i<B;i++){double g=gauss(child(k,i));tv[i]=-truth(child(k,i),-g,T-1,-1e9,1e9); if(tv[i]>bv)bv=tv[i];}
    printf("%d",t);
    for(int a=0;a<5;a++){MODE=a<3?0:a-2; int d=a<3?d0+a:d0; gen++;nodes=anodes=0;nseen=0;rng=k; int m=rootmove(k,d); printf(" %.4f %ld %ld",bv-tv[m],nodes,anodes);}
    printf("\n");fflush(stdout);} }
