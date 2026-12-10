/* Own FISTP64 fixture. No original executable or samples. */
#include <stdint.h>
#include <stdio.h>
int main(void){
 uint32_t v[]={0,0x80000000,0x3fc00000,0xbfc00000,0x3f000000,0xbf000000,0x5f000000,0xdf000000,0x7f7fffff,0x5e800000,0xde800000,0x5effffff};
 for(unsigned pc=0;pc<4;pc++){if(pc==1)continue;for(unsigned rc=0;rc<4;rc++){
 uint16_t cw=0x7f|(pc<<8)|(rc<<10);
 for(unsigned i=0;i<12;i++){uint64_t result;uint16_t sw;
 __asm__ volatile("fninit; fldcw %3; flds %2; fistpq %0; fnstsw %1":"=m"(result),"=m"(sw):"m"(v[i]),"m"(cw):"st");
 fwrite(&result,1,8,stdout);fwrite(&sw,1,2,stdout);
 }}}return 0;
}
