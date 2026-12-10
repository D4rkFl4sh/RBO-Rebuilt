/* Synthetic hardware x87 reference for FILD i32 / FIDIV i32 / FSTP binary32.
 * No game bytes. Standalone test process; compiler must use x86 GCC assembly. */
#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>
int main(void) {
    int32_t a,b;unsigned control;
    while (scanf("%" SCNd32 " %" SCNd32 " %u",&a,&b,&control)==3) {
        uint16_t cw=(uint16_t)control,middle,status,final_cw,saved_cw;
        unsigned char extended[10];uint32_t value;
        __asm__ volatile("fnstcw %0":"=m"(saved_cw));
        __asm__ volatile(
            "fninit\n\tfldcw %[cw]\n\tfildl %[a]\n\tfidivl %[b]\n\t"
            "fnstsw %[middle]\n\tfstpt %[extended]\n\tfldt %[extended]\n\t"
            "fstps %[value]\n\tfnstsw %[status]\n\tfnstcw %[final_cw]"
            : [middle] "=m"(middle),[extended] "=m"(extended),[value] "=m"(value),[status] "=m"(status),[final_cw] "=m"(final_cw)
            : [cw] "m"(cw),[a] "m"(a),[b] "m"(b)
            : "st","memory");
        __asm__ volatile("fnclex\n\tfldcw %0"::"m"(saved_cw):"memory");
        printf("{\"extended\":\"");for(int i=9;i>=0;--i)printf("%02x",extended[i]);
        printf("\",\"middle_status\":%u,\"value\":%" PRIu32 ",\"status\":%u,\"control\":%u}\n",middle,value,status,final_cw);
    }
    return ferror(stdin)?1:0;
}
