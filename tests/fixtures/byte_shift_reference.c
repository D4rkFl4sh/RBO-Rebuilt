/* Own x64 hardware SHR8 reference, no source game code. */
#include <stdint.h>
#include <stdio.h>
#include <fcntl.h>
#include <io.h>
int main(void){
    _setmode(_fileno(stdout),_O_BINARY);unsigned flags[]={0x202,0xad7};
    for(unsigned f=0;f<2;f++)for(unsigned value=0;value<256;value++)for(unsigned count=0;count<32;count++){
        uint64_t original,after,input=flags[f];unsigned char result;
        __asm__ volatile("pushfq; popq %[original]; pushq %[input]; popfq; movb %[v],%%al; movb %[n],%%cl; shrb %%cl,%%al; pushfq; popq %[after]; movb %%al,%[result]; pushq %[original]; popfq"
            :[original]"=&r"(original),[after]"=&r"(after),[result]"=m"(result)
            :[input]"r"(input),[v]"m"(value),[n]"m"(count):"rax","rcx","cc");
        uint32_t record[]={result,(uint32_t)after};if(fwrite(record,sizeof(record),1,stdout)!=1)return 2;
    }return 0;
}
