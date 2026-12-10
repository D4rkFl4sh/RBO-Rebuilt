/* Own FILD64/FADD32 contract for extended finite animation accumulators. */
#include <stdint.h>
#include <stdio.h>
#include <fcntl.h>
#include <io.h>
int main(void) {
 _setmode(_fileno(stdout), _O_BINARY);
 const int64_t a[]={0,1,-1,1025,-1025,2147483647LL,-2147483648LL,INT64_MAX,INT64_MIN};
 const uint32_t b[]={0,0x80000000,0x3f800000,0xbf800000,0x44802000,0xc4802000,
                     0x4b800001,0xcb800001,0x7f7fffff,0xff7fffff,0x00800000,0x80800000};
 for(unsigned pc=0;pc<4;pc++){if(pc==1)continue;for(unsigned rc=0;rc<4;rc++){
  uint16_t cw=0x7f|(pc<<8)|(rc<<10);
  for(unsigned i=0;i<sizeof(a)/sizeof(a[0]);i++)for(unsigned j=0;j<sizeof(b)/sizeof(b[0]);j++){
   unsigned char out[10];uint16_t sw;
   __asm__ volatile("fninit; fldcw %4; fildq %2; fadds %3; fnstsw %1; fstpt %0"
    :"=m"(out),"=m"(sw):"m"(a[i]),"m"(b[j]),"m"(cw):"st");
   fwrite(out,1,10,stdout);fwrite(&sw,1,2,stdout);
  }
 }}return 0;
}
