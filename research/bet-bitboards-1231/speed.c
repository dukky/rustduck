// Price of three-input gates over 8 boards (AVX-512) and 4 boards (AVX2), throughput and as a chain. gcc -O3 -march=native speed.c
#include <immintrin.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>
static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec*1e9+t.tv_nsec;}
#define N 256
static uint64_t in[96][8] __attribute__((aligned(64)));
int main(void){
  uint64_t s=1; for(int i=0;i<96;i++)for(int j=0;j<8;j++){s^=s<<13;s^=s>>7;s^=s<<17;in[i][j]=s;}
  long R=2000000; double t; uint64_t sink=0;
#define RUN(name,gates,...) {double best=1e18;for(int k=0;k<9;k++){t=now();for(long r=0;r<R/8;r++){__VA_ARGS__}double d=(now()-t)/(R/8);if(d<best)best=d;}printf("%-46s %7.2f ns, %.3f ns a gate\n",name,best,best/(gates));}
#ifdef __AVX512F__
  {__m512i a=_mm512_load_si512(in[0]),acc=a;
#define Z(i) _mm512_load_si512(in[(i)%96])
  RUN("AVX-512, 64 gates apart, summed by xor",64,{for(int g=0;g<64;g++)acc=_mm512_xor_si512(acc,_mm512_ternarylogic_epi64(Z(g),Z(g+7),Z(g+31),0x68));})
  RUN("AVX-512, 64 gates in a chain",64,{for(int g=0;g<64;g++)acc=_mm512_ternarylogic_epi64(acc,Z(g+7),Z(g+31),0x68);})
  __m512i c=_mm512_setzero_si512();
  RUN("AVX-512, 64 gates, counted and weighed",64,{for(int g=0;g<64;g++)c=_mm512_add_epi64(c,_mm512_mullo_epi32(_mm512_popcnt_epi64(_mm512_ternarylogic_epi64(Z(g),Z(g+7),Z(g+31),0x68)),Z(g+3)));})
  sink+=_mm512_reduce_add_epi64(acc)+_mm512_reduce_add_epi64(c);}
#endif
  {__m256i acc=_mm256_load_si256((void*)in[0]),c=_mm256_setzero_si256();
#define Y(i) _mm256_load_si256((void*)in[(i)%96])
#define Y2(i) _mm256_load_si256((void*)(in[(i)%96]+4))
  RUN("AVX2, 64 gates (3 plain steps each) x 8 boards",64,{for(int g=0;g<64;g++){__m256i u=_mm256_and_si256(Y(g),_mm256_xor_si256(Y(g+7),Y(g+31))),v=_mm256_and_si256(Y2(g),_mm256_xor_si256(Y2(g+7),Y2(g+31)));acc=_mm256_xor_si256(acc,_mm256_xor_si256(u,v));__asm__ volatile(""::"x"(acc));}})
  RUN("AVX2, 64 gates x 8 boards in a chain",64,{for(int g=0;g<64;g++){acc=_mm256_and_si256(Y(g),_mm256_xor_si256(acc,Y(g+31)));__m256i v=_mm256_and_si256(Y2(g),_mm256_xor_si256(acc,Y2(g+31)));acc=_mm256_xor_si256(acc,v);}})
  const __m256i lo=_mm256_set1_epi8(15),tb=_mm256_setr_epi8(0,1,1,2,1,2,2,3,1,2,2,3,2,3,3,4,0,1,1,2,1,2,2,3,1,2,2,3,2,3,3,4);
#define PC(v) _mm256_sad_epu8(_mm256_add_epi8(_mm256_shuffle_epi8(tb,_mm256_and_si256(v,lo)),_mm256_shuffle_epi8(tb,_mm256_and_si256(_mm256_srli_epi16(v,4),lo))),_mm256_setzero_si256())
  RUN("AVX2, 64 gates x 8 boards, counted and weighed",64,{for(int g=0;g<64;g++){__m256i u=_mm256_and_si256(Y(g),_mm256_xor_si256(Y(g+7),Y(g+31))),v=_mm256_and_si256(Y2(g),_mm256_xor_si256(Y2(g+7),Y2(g+31)));c=_mm256_add_epi64(c,_mm256_add_epi64(_mm256_mullo_epi16(PC(u),Y(g+3)),_mm256_mullo_epi16(PC(v),Y2(g+3))));}})
  sink+=_mm256_extract_epi64(acc,0)+_mm256_extract_epi64(c,1);}
  printf("%lu\n",(unsigned long)sink); }
