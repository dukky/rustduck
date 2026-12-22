// opt TRAIN HOLD ORDER_IN ORDER_OUT ITERS(millions) T0 SEED : anneal pair->chunk grouping (ORDER_IN "-" = activity order)
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <math.h>
#define P 768
typedef uint64_t u;
static u s=88172645463325252ull;static u rn(){s^=s<<13;s^=s>>7;s^=s<<17;return s;}
static u*load(char*f,long*ns,long*wd){FILE*h=fopen(f,"rb");fseek(h,0,SEEK_END);long n=ftell(h)/96;rewind(h);uint8_t*b=malloc(n*96);if(fread(b,96,n,h)!=n)exit(1);fclose(h);long w=(n+63)/64;u*x=calloc(P*w,8);for(long i=0;i<n;i++)for(int p=0;p<P;p++)if(b[i*96+p/8]>>(p%8)&1)x[p*w+i/64]|=1ull<<(i%64);free(b);*ns=n;*wd=w;return x;}
static long cc(u*x,long w,int*c){u*a=x+c[0]*w,*b=x+c[1]*w,*d=x+c[2]*w,*e=x+c[3]*w;long t=0;for(long i=0;i<w;i++)t+=__builtin_popcountll(a[i]|b[i]|d[i]|e[i]);return t;}
static double tot(u*x,long w,long n,int*o){long t=0;for(int i=0;i<P;i+=4)t+=cc(x,w,o+i);return 2.0*t/n;}
int main(int c,char**v){long n,w,hn,hw;u*x=load(v[1],&n,&w),*h=load(v[2],&hn,&hw);int o[P];long f[P];for(int p=0;p<P;p++){f[p]=0;for(long i=0;i<w;i++)f[p]+=__builtin_popcountll(x[p*w+i]);o[p]=p;}
double fl=0;for(int p=0;p<P;p++)fl+=f[p];printf("samples %ld hold %ld floor(pairs/4) %.2f identity %.2f\n",n,hn,2*fl/n/4,tot(h,hw,hn,o));
if(strcmp(v[3],"-")){FILE*g=fopen(v[3],"r");for(int i=0;i<P;i++)if(fscanf(g,"%d",o+i)!=1)exit(2);fclose(g);}
else for(int i=1;i<P;i++)for(int j=i;j&&f[o[j]]>f[o[j-1]];j--){int t=o[j];o[j]=o[j-1];o[j-1]=t;}
printf("start: train %.2f hold %.2f\n",tot(x,w,n,o),tot(h,hw,hn,o));
long it=atof(v[5])*1e6;double T0=atof(v[6])*n;s^=atol(v[7])*0x9E3779B97F4A7C15ull;long C[P/4];for(int i=0;i<P/4;i++)C[i]=cc(x,w,o+4*i);
for(long t=0;t<it;t++){int a=rn()%P,b=rn()%P,A=a/4,B=b/4;if(A==B)continue;double T=T0*pow(1e-3,(double)t/it);if(t>it*.95)T=0;int q=o[a];o[a]=o[b];o[b]=q;long na=cc(x,w,o+4*A),nb=cc(x,w,o+4*B);long d=na+nb-C[A]-C[B];if(d<=0||(T>0&&(rn()>>11)*0x1p-53<exp(-d/T))){C[A]=na;C[B]=nb;}else{q=o[a];o[a]=o[b];o[b]=q;}}
int id[P/4];for(int i=0;i<P/4;i++)id[i]=i;for(int i=1;i<P/4;i++)for(int j=i;j&&C[id[j]]>C[id[j-1]];j--){int t=id[j];id[j]=id[j-1];id[j-1]=t;}
int r[P];for(int i=0;i<P;i++)r[i]=o[4*id[i/4]+i%4];
printf("final: train %.2f hold %.2f\n",tot(x,w,n,r),tot(h,hw,hn,r));FILE*g=fopen(v[4],"w");for(int i=0;i<P;i++)fprintf(g,"%d ",r[i]);fclose(g);}
