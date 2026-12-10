/* Own SDK primary-surface preparation probe; hidden window, no mode change. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <ddraw.h>
#include <stdio.h>
typedef HRESULT(WINAPI *Create)(GUID*,void**,REFIID,IUnknown*);
static const GUID draw7={0x15e65ec0,0x3b9c,0x11d2,{0xb9,0x2f,0,0x60,0x97,0x97,0xea,0x5b}};
int main(void){
    HMODULE module=LoadLibraryExA("ddraw.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!module)return 2;
    Create create=(Create)GetProcAddress(module,"DirectDrawCreateEx");IDirectDraw7 *dd=NULL;
    if(!create || FAILED(create(NULL,(void**)&dd,&draw7,NULL)))return 3;
    WNDCLASSW klass={0};klass.lpfnWndProc=DefWindowProcW;klass.hInstance=GetModuleHandleW(NULL);klass.lpszClassName=L"RBO surface feasibility";if(!RegisterClassW(&klass))return 4;
    HWND window=CreateWindowW(klass.lpszClassName,L"RBO surface feasibility",WS_OVERLAPPEDWINDOW,0,0,128,128,NULL,NULL,klass.hInstance,NULL);if(!window)return 5;
    HRESULT coop=IDirectDraw7_SetCooperativeLevel(dd,window,DDSCL_NORMAL);
    printf("{\"pointer_bytes\":%u,\"cooperation\":%lu,\"surfaces\":[",(unsigned)sizeof(void*),(DWORD)coop);
    for(unsigned i=0;i<2;i++) {
        DDSURFACEDESC2 d={0};d.dwSize=sizeof(d);d.dwFlags=DDSD_CAPS;d.ddsCaps.dwCaps=DDSCAPS_PRIMARYSURFACE|(i?DDSCAPS_3DDEVICE:0);
        IDirectDrawSurface7 *surface=NULL;HRESULT result=IDirectDraw7_CreateSurface(dd,&d,&surface,NULL);
        IDirectDrawClipper *clipper=NULL;HRESULT clipping=IDirectDraw7_CreateClipper(dd,0,&clipper,NULL);
        HRESULT clipwindow=clipper?IDirectDrawClipper_SetHWnd(clipper,0,window):E_FAIL;
        HRESULT attached=(surface && clipper)?IDirectDrawSurface7_SetClipper(surface,clipper):E_FAIL;
        DDCOLORKEY key={0,0};HRESULT color=surface?IDirectDrawSurface7_SetColorKey(surface,DDCKEY_SRCBLT,&key):E_FAIL;
        DDSURFACEDESC2 actual={0};actual.dwSize=sizeof(actual);HRESULT queried=surface?IDirectDrawSurface7_GetSurfaceDesc(surface,&actual):E_FAIL;
        printf("%s{\"caps\":%lu,\"created\":%lu,\"color_key\":%lu,\"queried\":%lu,\"width\":%lu,\"height\":%lu,\"bits\":%lu,\"descriptor_hex\":\"",i?",":"",d.ddsCaps.dwCaps,(DWORD)result,(DWORD)color,(DWORD)queried,actual.dwWidth,actual.dwHeight,actual.ddpfPixelFormat.dwRGBBitCount);
        for(unsigned j=0;j<sizeof(actual);j++)printf("%02x",((unsigned char*)&actual)[j]);printf("\",\"clipper_created\":%lu,\"clipper_window\":%lu,\"clipper_attached\":%lu}",(DWORD)clipping,(DWORD)clipwindow,(DWORD)attached);
        if(clipper)IDirectDrawClipper_Release(clipper);
        if(surface)IDirectDrawSurface7_Release(surface);
    }
    puts("]}");IDirectDraw7_Release(dd);DestroyWindow(window);UnregisterClassW(klass.lpszClassName,klass.hInstance);FreeLibrary(module);return 0;
}
