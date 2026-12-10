/* Own SDK enumeration oracle. No original game process/modules or input state. */
#define CINTERFACE
#define COBJMACROS
#define DIRECTINPUT_VERSION 0x0800
#include <windows.h>
#include <dinput.h>
#include <stdio.h>
#include <stddef.h>
static BYTE captured[sizeof(DIDEVICEINSTANCEA)];static DWORD count;
static BOOL CALLBACK collect(const DIDEVICEINSTANCEA *instance,void *context){
    (void)context;if(instance->dwSize!=sizeof(DIDEVICEINSTANCEA))return DIENUM_STOP;
    CopyMemory(captured,instance,sizeof(captured));count++;return DIENUM_STOP;
}
int main(void){
    const GUID iid={0xbf798030,0x483a,0x4da2,{0xaa,0x99,0x5d,0x64,0xed,0x36,0x97,0}};
    typedef HRESULT (WINAPI *Create)(HINSTANCE,DWORD,REFIID,void**,IUnknown*);
    HMODULE module=LoadLibraryExA("dinput8.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!module)return 2;
    Create create=(Create)GetProcAddress(module,"DirectInput8Create");IDirectInput8A *parent=NULL;
    HRESULT hr=create?create(GetModuleHandleA(NULL),0x800,&iid,(void**)&parent,NULL):E_FAIL;
    if(FAILED(hr)||!parent){FreeLibrary(module);return 3;}
    hr=parent->lpVtbl->EnumDevices(parent,DI8DEVCLASS_GAMECTRL,collect,NULL,DIEDFL_ATTACHEDONLY);
    ULONG references=parent->lpVtbl->Release(parent);FreeLibrary(module);
    printf("{\"object_size\":%u,\"object_type_offset\":%u,",(unsigned)sizeof(DIDEVICEOBJECTINSTANCEA),(unsigned)offsetof(DIDEVICEOBJECTINSTANCEA,dwType));
    printf("\"result\":%lu,\"count\":%lu,\"instance_size\":%u,\"release\":%lu,\"instance\":[",(DWORD)hr,count,(unsigned)sizeof(DIDEVICEINSTANCEA),references);
    if(count)for(unsigned i=0;i<sizeof(captured);i++){if(i)printf(",");printf("%u",captured[i]);}
    printf("]}\n");return 0;
}
