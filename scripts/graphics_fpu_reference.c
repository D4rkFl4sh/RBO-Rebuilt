/* Own finite graphics-table arithmetic reference. No game code/assets.
 * Compile independently for i686 and x64; stdout is a binary numeric fixture.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <fcntl.h>
#include <io.h>
int main(int argc,char **argv) {
    if(argc!=2) return 2;
    uint32_t coefficient=(uint32_t)strtoul(argv[1],0,10);
    unsigned pcs[]={0,2,3};
    _setmode(_fileno(stdout),_O_BINARY);
    for(unsigned p=0;p<3;p++) for(unsigned rc=0;rc<4;rc++) {
        uint16_t cw=(uint16_t)(0x7f|(pcs[p]<<8)|(rc<<10)),sw;
        __asm__ volatile("fninit; fldcw %0"::"m"(cw));
        for(int index=0;index<360;index++) {
            uint32_t values[3];
            __asm__ volatile(
                "fildl %[index]; fmuls %[coef]; fld %%st(0); fsin; fstps %[s];"
                "fld %%st(0); fcos; fstps %[c]; fptan; fstp %%st(0); fstps %[t]"
                :[s]"=m"(values[0]),[c]"=m"(values[1]),[t]"=m"(values[2])
                :[index]"m"(index),[coef]"m"(coefficient):"st","st(1)");
            if(fwrite(values,sizeof values,1,stdout)!=1) return 3;
        }
        __asm__ volatile("fnstsw %0":"=m"(sw));
        fwrite(&cw,2,1,stdout);fwrite(&sw,2,1,stdout);
    }
    return ferror(stdout)?3:0;
}
