/* Own numerical fixture: no original game code or data. SDK x86/x64 oracle
 * for the finite extended additions used by the camera matrices. */
#include <stdio.h>
#include <stdint.h>
#include <string.h>
int main(void) {
    char left[32], right[32]; unsigned control;
    while (scanf("%31s %31s %x", left, right, &control)==3) {
        unsigned char a[16]={0}, b[16]={0}, result[16]={0};
        unsigned char saved[128] __attribute__((aligned(16)));
        unsigned short cw=(unsigned short)control, status;
        if(strlen(left)!=20 || strlen(right)!=20) return 2;
        for(int i=0;i<10;i++) {
            unsigned x,y;
            if(sscanf(left+2*i,"%2x",&x)!=1 || sscanf(right+2*i,"%2x",&y)!=1) return 3;
            a[9-i]=(unsigned char)x; b[9-i]=(unsigned char)y;
        }
        __asm__ volatile("fnsave %0\n\tfldcw %4\n\tfldt %2\n\tfldt %3\n\tfaddp\n\tfnstsw %1\n\tfstpt %5\n\tfrstor %0"
            : "+m"(saved), "=m"(status) : "m"(a), "m"(b), "m"(cw), "m"(result) : "memory");
        for(int i=9;i>=0;i--) printf("%02x",result[i]);
        printf(" %04x\n",status);
    }
    return 0;
}
