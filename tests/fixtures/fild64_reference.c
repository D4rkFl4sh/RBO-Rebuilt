/* Own integer-load x87 contract: no source game instructions or data. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <limits.h>
int main(void) {
 const int64_t values[]={0,1,-1,INT64_MIN,INT64_MAX,9007199254740993LL,-9007199254740993LL,2147483648LL,-2147483649LL};
 puts("[");int first=1;
 for(unsigned pc=0;pc<4;pc++){if(pc==1)continue;for(unsigned rc=0;rc<4;rc++){
 uint16_t cw=0x7f|(pc<<8)|(rc<<10);
 for(unsigned j=0;j<sizeof(values)/sizeof(values[0]);j++){
 unsigned char out[10];uint16_t sw;int64_t value=values[j];
 __asm__ volatile("fninit; fldcw %3; fildq %2; fnstsw %1; fstpt %0":"=m"(out),"=m"(sw):"m"(value),"m"(cw):"st");
 uint64_t significand;uint16_t exponent;memcpy(&significand,out,8);memcpy(&exponent,out+8,2);
 printf("%s{\"control\":%u,\"value\":%lld,\"bits\":\"%04x%016llx\",\"status\":%u}",first?"":",\n",cw,(long long)value,exponent,(unsigned long long)significand,sw);first=0;
 }}}puts("\n]");return 0;
}
