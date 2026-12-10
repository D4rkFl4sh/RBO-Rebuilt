/* Raw Win32 CreateThread floating environment. Built without C runtime startup. */
#include <windows.h>
struct State {WORD control;DWORD mxcsr;};
static DWORD WINAPI capture(void *p){
 struct State *s=(struct State*)p;
 __asm__ volatile("fnstcw %0":"=m"(s->control));
 __asm__ volatile("stmxcsr %0":"=m"(s->mxcsr));
 return 1;
}
static void write_text(const char *text){DWORD n=0;WriteFile(GetStdHandle(STD_OUTPUT_HANDLE),text,(DWORD)lstrlenA(text),&n,NULL);}
void entry(void){
 /* Source platform DLL set, system directory only. No original game DLL/code. */
 const char *names[4]={"dsound.dll","ddraw.dll","dinput8.dll","imm32.dll"};HMODULE modules[4];
 for(unsigned i=0;i<4;i++){modules[i]=LoadLibraryExA(names[i],NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!modules[i])ExitProcess(3);}
 WORD original;DWORD original_mxcsr;char output[512];
 __asm__ volatile("fnstcw %0":"=m"(original));__asm__ volatile("stmxcsr %0":"=m"(original_mxcsr));
 write_text("[");
 for(unsigned precision=0;precision<3;precision++)for(unsigned rounding=0;rounding<4;rounding++){
  WORD control=(WORD)(0x7f|(precision==0?0:precision==1?0x200:0x300)|(rounding<<10));
  DWORD mxcsr=0x1f80|(rounding<<13);struct State child;child.control=0;child.mxcsr=0;
  __asm__ volatile("fldcw %0"::"m"(control));__asm__ volatile("ldmxcsr %0"::"m"(mxcsr));
  HANDLE thread=CreateThread(NULL,0,capture,&child,0,NULL);if(!thread)ExitProcess(2);
  DWORD wait=WaitForSingleObject(thread,2000),exit=0;BOOL queried=GetExitCodeThread(thread,&exit),closed=CloseHandle(thread);
  WORD parent_after;__asm__ volatile("fnstcw %0":"=m"(parent_after));
  __asm__ volatile("fldcw %0"::"m"(original));__asm__ volatile("ldmxcsr %0"::"m"(original_mxcsr));
  wsprintfA(output,"%s{\"pointer_bytes\":%u,\"parent_requested\":%u,\"parent_after\":%u,\"child_control\":%u,\"parent_mxcsr\":%lu,\"child_mxcsr\":%lu,\"wait\":%lu,\"exit\":%lu,\"queried\":%lu,\"closed\":%lu}",(precision||rounding)?",":"",(unsigned)sizeof(void*),(unsigned)control,(unsigned)parent_after,(unsigned)child.control,mxcsr,child.mxcsr,wait,exit,(DWORD)queried,(DWORD)closed);
  write_text(output);
 }
 write_text("]\n");for(unsigned i=0;i<4;i++)FreeLibrary(modules[i]);ExitProcess(0);
}
