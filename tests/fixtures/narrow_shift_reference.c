/* Own hardware SHL/SHR8/16 oracle; no game bytes. */
#include <stdint.h>
#include <stdio.h>
#include <fcntl.h>
#include <io.h>
#ifdef __x86_64__
typedef uint64_t flagword;
#define SAVE "pushfq; popq "
#define RESTORE "pushq "
#define POPFLAGS "; popfq; "
#else
typedef uint32_t flagword;
#define SAVE "pushfl; popl "
#define RESTORE "pushl "
#define POPFLAGS "; popfl; "
#endif
#define RUN(OP) __asm__ volatile(SAVE "%[old]; " RESTORE "%[input]" POPFLAGS "movl %[value],%%eax; movl %[count],%%ecx; " OP "; " SAVE "%[after]; movl %%eax,%[result]; " RESTORE "%[old]" POPFLAGS :[old]"=&r"(old),[after]"=&r"(after),[result]"=m"(result):[input]"r"(input),[value]"m"(value),[count]"m"(count):"eax","ecx","cc","memory")
int main(void){
 _setmode(_fileno(stdout),_O_BINARY);unsigned vals[]={0,1,2,3,255,256,257,0x7fff,0x8000,0x8001,0xff00,0xfffe,0xffff,0x1234,0xaaaa,0x5555};
 for(unsigned width=8;width<=16;width+=8)for(unsigned left=0;left<2;left++)for(unsigned f=0;f<2;f++)for(unsigned i=0;i<(width==8?256:16);i++)for(unsigned count=0;count<64;count++){
  unsigned value=width==8?i:vals[i],result;flagword old,after,input=f?0xad7:0x202;
  if(width==8){if(left){RUN("shlb %%cl,%%al");}else{RUN("shrb %%cl,%%al");}}
  else {if(left){RUN("shlw %%cl,%%ax");}else{RUN("shrw %%cl,%%ax");}}
  uint32_t record[]={result&((1u<<width)-1),(uint32_t)after};if(fwrite(record,sizeof(record),1,stdout)!=1)return 2;
 }return 0;
}
