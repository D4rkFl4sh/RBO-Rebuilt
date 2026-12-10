/* Own SDK DirectSound factory/ABI oracle; creates/releases primary buffer only; never plays audio. */
#define CINTERFACE
#define COBJMACROS
#define DIRECTSOUND_VERSION 0x0800
#include <windows.h>
#include <dsound.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
int main(int argc,char **argv){
    typedef HRESULT(WINAPI *Create)(LPCGUID,LPDIRECTSOUND8*,LPUNKNOWN);
    HMODULE module=LoadLibraryExA("dsound.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!module)return 2;
    Create create=(Create)GetProcAddress(module,"DirectSoundCreate8");IDirectSound8 *object=NULL;
    HRESULT result=create?create(NULL,&object,NULL):E_FAIL;HRESULT cooperative=0;
    int primary=argc>1&&!strcmp(argv[1],"--primary");
    HRESULT buffered=0;ULONG buffer_released=0;
    HWND window=NULL;if(primary||(argc>1&&!strcmp(argv[1],"--cooperation"))){
        window=CreateWindowExA(0,"STATIC","Own DirectSound ABI probe",WS_POPUP,0,0,32,32,NULL,NULL,GetModuleHandleA(NULL),NULL);
        if(!window){if(object)object->lpVtbl->Release(object);FreeLibrary(module);return 3;}
        if(object)cooperative=object->lpVtbl->SetCooperativeLevel(object,window,DSSCL_NORMAL);
    }
    if(primary&&object&&SUCCEEDED(cooperative)){
        DSBUFFERDESC descriptor={0};descriptor.dwSize=sizeof(descriptor);descriptor.dwFlags=DSBCAPS_PRIMARYBUFFER;
        IDirectSoundBuffer *buffer=NULL;buffered=object->lpVtbl->CreateSoundBuffer(object,&descriptor,&buffer,NULL);
        if(buffer)buffer_released=buffer->lpVtbl->Release(buffer);
    }
    printf("{\"buffered\":%lu,\"buffer_released\":%lu,",(DWORD)buffered,buffer_released);
    ULONG count=object?object->lpVtbl->Release(object):0;if(window)DestroyWindow(window);
    FreeLibrary(module);
    printf("\"cooperation\":%lu,",(DWORD)cooperative);
    printf("\"created\":%lu,\"released\":%lu,\"descriptor_size\":%u,\"format_offset\":%u,\"guid_offset\":%u,\"release_slot\":%u,\"cooperation_slot\":%u}\n",(DWORD)result,count,(unsigned)sizeof(DSBUFFERDESC),(unsigned)offsetof(DSBUFFERDESC,lpwfxFormat),(unsigned)offsetof(DSBUFFERDESC,guid3DAlgorithm),(unsigned)(offsetof(IDirectSound8Vtbl,Release)/sizeof(void*)),(unsigned)(offsetof(IDirectSound8Vtbl,SetCooperativeLevel)/sizeof(void*)));
    return 0;
}
