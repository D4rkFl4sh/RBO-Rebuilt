/* Own SDK offscreen fill/readback contract, hidden window; no game assets. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <ddraw.h>
#include <stdio.h>
typedef HRESULT(WINAPI *Create)(GUID*,void**,REFIID,IUnknown*);
static const GUID draw7={0x15e65ec0,0x3b9c,0x11d2,{0xb9,0x2f,0,0x60,0x97,0x97,0xea,0x5b}};
int main(void){
    HMODULE module=LoadLibraryExA("ddraw.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!module)return 2;
    Create create=(Create)GetProcAddress(module,"DirectDrawCreateEx");IDirectDraw7 *dd=NULL;if(!create || FAILED(create(NULL,(void**)&dd,&draw7,NULL)))return 3;
    WNDCLASSW klass={0};klass.lpfnWndProc=DefWindowProcW;klass.hInstance=GetModuleHandleW(NULL);klass.lpszClassName=L"RBO offscreen contract";if(!RegisterClassW(&klass))return 4;
    HWND window=CreateWindowW(klass.lpszClassName,L"RBO offscreen contract",WS_OVERLAPPEDWINDOW,0,0,128,128,NULL,NULL,klass.hInstance,NULL);if(!window)return 5;
    HRESULT coop=IDirectDraw7_SetCooperativeLevel(dd,window,DDSCL_NORMAL);
    DDSURFACEDESC2 input={0};input.dwSize=sizeof(input);input.dwFlags=DDSD_CAPS|DDSD_WIDTH|DDSD_HEIGHT;input.dwWidth=640;input.dwHeight=480;input.ddsCaps.dwCaps=DDSCAPS_OFFSCREENPLAIN|DDSCAPS_3DDEVICE;
    IDirectDrawSurface7 *surface=NULL;HRESULT created=IDirectDraw7_CreateSurface(dd,&input,&surface,NULL);if(!surface)return 6;
    DDCOLORKEY key={0,0};HRESULT color=IDirectDrawSurface7_SetColorKey(surface,DDCKEY_SRCBLT,&key);
    DDSURFACEDESC2 descriptor={0};descriptor.dwSize=sizeof(descriptor);HRESULT queried=IDirectDrawSurface7_GetSurfaceDesc(surface,&descriptor);
    DDBLTFX fx={0};fx.dwSize=sizeof(fx);HRESULT filled=IDirectDrawSurface7_Blt(surface,NULL,NULL,NULL,DDBLT_COLORFILL,&fx);
    DDSURFACEDESC2 pixels={0};pixels.dwSize=sizeof(pixels);HRESULT locked=IDirectDrawSurface7_Lock(surface,NULL,&pixels,DDLOCK_WAIT|DDLOCK_READONLY,NULL);unsigned checked=0,nonblack=0;
    if(locked==0 && pixels.lpSurface && pixels.lPitch>0 && pixels.ddpfPixelFormat.dwRGBBitCount==32){
        DWORD mask=pixels.ddpfPixelFormat.dwRBitMask|pixels.ddpfPixelFormat.dwGBitMask|pixels.ddpfPixelFormat.dwBBitMask;
        for(unsigned y=0;y<pixels.dwHeight;y++){DWORD *row=(DWORD*)((unsigned char*)pixels.lpSurface+y*pixels.lPitch);for(unsigned x=0;x<pixels.dwWidth;x++){checked++;if(row[x]&mask)nonblack++;}}
    }
    HRESULT unlocked=locked==0?IDirectDrawSurface7_Unlock(surface,NULL):E_FAIL;
    printf("{\"pointer_bytes\":%u,\"cooperation\":%lu,\"created\":%lu,\"color_key\":%lu,\"queried\":%lu,\"filled\":%lu,\"locked\":%lu,\"unlocked\":%lu,\"pixels_checked\":%u,\"nonblack_pixels\":%u,\"descriptor_hex\":\"",(unsigned)sizeof(void*),(DWORD)coop,(DWORD)created,(DWORD)color,(DWORD)queried,(DWORD)filled,(DWORD)locked,(DWORD)unlocked,checked,nonblack);
    for(unsigned i=0;i<sizeof(descriptor);i++)printf("%02x",((unsigned char*)&descriptor)[i]);puts("\"}");
    IDirectDrawSurface7_Release(surface);IDirectDraw7_Release(dd);DestroyWindow(window);UnregisterClassW(klass.lpszClassName,klass.hInstance);FreeLibrary(module);return 0;
}
