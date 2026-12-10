/* Own finite FSUBR fixture; raw 80-bit result and x87 status. */
#include <stdint.h>
#include <stdio.h>
int main(void){
 uint32_t a[]={0,0x80000000,0x3f800000,0xbf800000,0x3f800001,0x33800000,0x44800000};
 for(unsigned pc=0;pc<4;pc++){if(pc==1)continue;for(unsigned rc=0;rc<4;rc++){
 uint16_t cw=0x7f|(pc<<8)|(rc<<10);
 for(unsigned i=0;i<7;i++)for(unsigned j=0;j<7;j++){
 unsigned char out[10];uint16_t sw;
 __asm__ volatile("fninit; fldcw %4; flds %2; fsubrs %3; fnstsw %1; fstpt %0":"=m"(out),"=m"(sw):"m"(a[i]),"m"(a[j]),"m"(cw):"st");
 fwrite(out,1,10,stdout);fwrite(&sw,1,2,stdout);
 }}}return 0;
}
