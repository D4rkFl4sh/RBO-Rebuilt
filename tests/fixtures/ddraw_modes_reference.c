/* Own SDK enumeration oracle; query only, no window or display changes. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <ddraw.h>
#include <ole2.h>
#include <stdio.h>
typedef HRESULT(WINAPI *Create)(GUID*,void**,REFIID,IUnknown*);
static const GUID draw7={0x15e65ec0,0x3b9c,0x11d2,{0xb9,0x2f,0,0x60,0x97,0x97,0xea,0x5b}};
typedef struct {unsigned count,selected;} State;
static HRESULT WINAPI callback(DDSURFACEDESC2 *d,void *opaque){
    State *s=(State*)opaque;
    if(s->count++)printf(",");
    printf("\"");for(unsigned i=0;i<sizeof(*d);i++)printf("%02x",((unsigned char*)d)[i]);printf("\"");
    if(d->dwWidth<=1024 && d->dwHeight<=768 && ++s->selected==100)return DDENUMRET_CANCEL;
    return DDENUMRET_OK;
}
int main(void){
    if(FAILED(CoInitialize(NULL)))return 2;
    HMODULE m=LoadLibraryExA("ddraw.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!m)return 3;
    Create create=(Create)GetProcAddress(m,"DirectDrawCreateEx");IDirectDraw7 *dd=NULL;
    if(!create || FAILED(create(NULL,(void**)&dd,&draw7,NULL)))return 4;
    State state={0,0};printf("{\"descriptors\":[");
    HRESULT result=IDirectDraw7_EnumDisplayModes(dd,0,NULL,&state,callback);
    printf("],\"pointer_bytes\":%u,\"result\":%lu,\"count\":%u,\"selected\":%u}\n",(unsigned)sizeof(void*),(DWORD)result,state.count,state.selected);
    IDirectDraw7_Release(dd);FreeLibrary(m);CoUninitialize();return result==DD_OK?0:5;
}
