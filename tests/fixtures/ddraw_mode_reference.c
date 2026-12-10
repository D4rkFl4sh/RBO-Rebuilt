/* Own SDK-based native oracle, built x86 and x64. Query only, no mode changes. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <ddraw.h>
#include <ole2.h>
#include <stdio.h>
#include <string.h>
typedef HRESULT (WINAPI *Create)(GUID*,void**,REFIID,IUnknown*);
static const GUID draw7={0x15e65ec0,0x3b9c,0x11d2,{0xb9,0x2f,0,0x60,0x97,0x97,0xea,0x5b}};
int main(void){
    HRESULT init=CoInitialize(NULL);if(FAILED(init))return 2;
    HMODULE module=LoadLibraryExA("ddraw.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);
    if(!module){CoUninitialize();return 3;}
    Create create=(Create)GetProcAddress(module,"DirectDrawCreateEx");
    IDirectDraw7 *object=NULL;DDSURFACEDESC2 description;memset(&description,0,sizeof(description));description.dwSize=sizeof(description);
    HRESULT created=create?create(NULL,(void**)&object,&draw7,NULL):E_FAIL;
    HRESULT queried=object?IDirectDraw7_GetDisplayMode(object,&description):E_FAIL;
    ULONG count=object?IDirectDraw7_Release(object):0;
    FreeLibrary(module);CoUninitialize();
    if(created!=DD_OK||queried!=DD_OK||description.lpSurface!=NULL){fprintf(stderr,"Unexpected query contract %08lx/%08lx\n",(DWORD)created,(DWORD)queried);return 4;}
    printf("{\"pointer_bytes\":%u,\"created\":%lu,\"queried\":%lu,\"released_count\":%lu,\"width\":%lu,\"height\":%lu,\"bits\":%lu,\"descriptor_hex\":\"",
        (unsigned)sizeof(void*),(DWORD)created,(DWORD)queried,(DWORD)count,description.dwWidth,description.dwHeight,description.ddpfPixelFormat.dwRGBBitCount);
    const unsigned char *bytes=(const unsigned char*)&description;
    for(unsigned i=0;i<sizeof(description);i++)printf("%02x",bytes[i]);
    puts("\"}");return 0;
}
