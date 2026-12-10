/* Own SDK probe: query Direct3D7 from default DirectDraw7. No game code. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <ddraw.h>
#include <d3d.h>
#include <ole2.h>
#include <stdio.h>
typedef HRESULT(WINAPI *Create)(GUID*,void**,REFIID,IUnknown*);
static const GUID draw7={0x15e65ec0,0x3b9c,0x11d2,{0xb9,0x2f,0,0x60,0x97,0x97,0xea,0x5b}};
static const GUID d3d7={0xf5049e77,0x4861,0x11d2,{0xa4,7,0,0xa0,0xc9,6,0x29,0xa8}};
static HRESULT WINAPI enumerate(char *description,char *name,D3DDEVICEDESC7 *caps,void *context){
    unsigned *count=(unsigned*)context;(*count)++;return D3DENUMRET_OK;
}
int main(void){
    if(FAILED(CoInitialize(NULL)))return 2;
    HMODULE module=LoadLibraryExA("ddraw.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!module)return 3;
    Create create=(Create)GetProcAddress(module,"DirectDrawCreateEx");
    IDirectDraw7 *dd=NULL;IDirect3D7 *d3d=NULL;unsigned count=0;
    HRESULT created=create?create(NULL,(void**)&dd,&draw7,NULL):E_FAIL;
    HRESULT queried=dd?IDirectDraw7_QueryInterface(dd,&d3d7,(void**)&d3d):E_FAIL;
    HRESULT enumerated=d3d?IDirect3D7_EnumDevices(d3d,enumerate,&count):E_NOINTERFACE;
    printf("{\"pointer_bytes\":%u,\"created\":%lu,\"queried\":%lu,\"enumerated\":%lu,\"devices\":%u,\"descriptor_bytes\":%u}\n",(unsigned)sizeof(void*),(DWORD)created,(DWORD)queried,(DWORD)enumerated,count,(unsigned)sizeof(D3DDEVICEDESC7));
    if(d3d)IDirect3D7_Release(d3d);if(dd)IDirectDraw7_Release(dd);FreeLibrary(module);CoUninitialize();return 0;
}
