/* Own hardware string-comparison oracle, no original code bytes. */
#include <stdint.h>
#include <stdio.h>
int main(void){
 for(unsigned repeat=0;repeat<2;repeat++)for(unsigned reverse=0;reverse<2;reverse++)for(unsigned flag=0;flag<2;flag++)for(unsigned count=0;count<=8;count++)for(unsigned mismatch=0;mismatch<=8;mismatch++){
  uint32_t a[8]={0,1,0xffffffff,0x80000000,0x7fffffff,0x1010,0x55555555,0xaaaaaaaa},b[8];
  for(unsigned i=0;i<8;i++)b[i]=a[i];if(mismatch<8)b[mismatch]^=0x80000001;
  const uint32_t *s=a+(reverse?7:0),*d=b+(reverse?7:0);const uint32_t *start_s=s,*start_d=d;size_t n=count,flags=((flag?0xad7:0x202)&~0x400)|(reverse?0x400:0),after;
  if(repeat)__asm__ volatile("pushq %[flags]; popfq; repe cmpsl; pushfq; popq %[after]; cld" : "+S"(s),"+D"(d),"+c"(n),[after]"=r"(after):[flags]"r"(flags):"cc","memory");
  else __asm__ volatile("pushq %[flags]; popfq; cmpsl; pushfq; popq %[after]; cld" : "+S"(s),"+D"(d),[after]"=r"(after):[flags]"r"(flags):"cc","memory");
  uint32_t out[4]={(uint32_t)((uintptr_t)s-(uintptr_t)start_s),(uint32_t)((uintptr_t)d-(uintptr_t)start_d),(uint32_t)n,(uint32_t)after&0xcd5};fwrite(out,sizeof(out),1,stdout);
 }
 return 0;
}
