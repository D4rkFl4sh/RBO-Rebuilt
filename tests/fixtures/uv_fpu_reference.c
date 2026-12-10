/* Own compiled x87 UV arithmetic reference, no game bytes. */
#include <stdint.h>
#include <stdio.h>
#include <fcntl.h>
#include <io.h>
int main(void){
 _setmode(_fileno(stdout),_O_BINARY);
 uint32_t av[]={0,0x80000000,0x3f800000,0xbf800000,0x3f800001,0x3f7fffff,0x43800000,0x3b800000,0x33800000,0x00800000,0x3eaaaaab,0xbeaaaaab},bv[]={0x3f000000,0x3eaaaaab,0xbf800000,0x33800000,0x00800000};unsigned pcs[]={0,2,3};
 for(unsigned p=0;p<3;p++)for(unsigned rc=0;rc<4;rc++)for(unsigned ai=0;ai<12;ai++)for(unsigned bi=0;bi<5;bi++){
 uint16_t cw=0x7f|(pcs[p]<<8)|(rc<<10),s1,s2,s3;uint32_t a=av[ai],b=bv[bi],sum,copy,div;
 __asm__ volatile("fninit; fldcw %[cw]; flds %[a]; fadds %[b]; fsts %[sum]; fnstsw %[s1]; flds %[b]; fld %%st(1); fstps %[copy]; fcomps %[a]; fnstsw %[s2]; fdivs %[b]; fstps %[div]; fnstsw %[s3]"
 :[sum]"=m"(sum),[copy]"=m"(copy),[div]"=m"(div),[s1]"=m"(s1),[s2]"=m"(s2),[s3]"=m"(s3):[cw]"m"(cw),[a]"m"(a),[b]"m"(b):"st","st(1)","st(2)","memory");
 uint32_t out[]={sum,copy,div,s1,s2,s3};if(fwrite(out,sizeof out,1,stdout)!=1)return 2;
 }return 0;
}
