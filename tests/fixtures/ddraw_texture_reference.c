/* Isolate legacy managed-texture availability; never dereference failure outputs. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <ddraw.h>
#include <stdio.h>
typedef HRESULT(WINAPI *Create)(GUID*,void**,REFIID,IUnknown*);
static const GUID iid={0x15e65ec0,0x3b9c,0x11d2,{0xb9,0x2f,0,0x60,0x97,0x97,0xea,0x5b}};
int main(void){
 HMODULE m=LoadLibraryExA("ddraw.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!m)return 2;
 Create create=(Create)GetProcAddress(m,"DirectDrawCreateEx");IDirectDraw7 *dd=NULL;
 if(!create||FAILED(create(NULL,(void**)&dd,&iid,NULL)))return 3;
 WNDCLASSW wc={0};wc.lpfnWndProc=DefWindowProcW;wc.hInstance=GetModuleHandleW(NULL);wc.lpszClassName=L"RBO legacy texture feasibility";if(!RegisterClassW(&wc))return 4;
 HWND w=CreateWindowW(wc.lpszClassName,L"RBO legacy texture feasibility",WS_OVERLAPPEDWINDOW,0,0,128,128,NULL,NULL,wc.hInstance,NULL);if(!w)return 5;
 HRESULT coop=IDirectDraw7_SetCooperativeLevel(dd,w,DDSCL_NORMAL);
 printf("{\"pointer_bytes\":%u,\"cooperation\":%lu,\"cases\":[",(unsigned)sizeof(void*),(DWORD)coop);
 for(unsigned i=0;i<2;i++){
  DDSURFACEDESC2 d={0};d.dwSize=sizeof(d);d.dwFlags=DDSD_CAPS|DDSD_WIDTH|DDSD_HEIGHT|DDSD_PIXELFORMAT|DDSD_TEXTURESTAGE;d.dwWidth=d.dwHeight=256;
  d.ddsCaps.dwCaps=DDSCAPS_TEXTURE;d.ddsCaps.dwCaps2=i?DDSCAPS2_TEXTUREMANAGE:0;
  d.ddpfPixelFormat.dwSize=sizeof(DDPIXELFORMAT);d.ddpfPixelFormat.dwFlags=DDPF_RGB|DDPF_ALPHAPIXELS;d.ddpfPixelFormat.dwRGBBitCount=16;
  d.ddpfPixelFormat.dwRBitMask=0x7c00;d.ddpfPixelFormat.dwGBitMask=0x3e0;d.ddpfPixelFormat.dwBBitMask=0x1f;d.ddpfPixelFormat.dwRGBAlphaBitMask=0x8000;
  IDirectDrawSurface7 *s=NULL;HRESULT hr=IDirectDraw7_CreateSurface(dd,&d,&s,NULL);
  printf("%s{\"managed\":%s,\"created\":%lu,\"nonnull_output\":%s}",i?",":"",i?"true":"false",(DWORD)hr,s?"true":"false");
  if(SUCCEEDED(hr)&&s)IDirectDrawSurface7_Release(s);
 }
 puts("]}");IDirectDraw7_Release(dd);DestroyWindow(w);UnregisterClassW(wc.lpszClassName,wc.hInstance);FreeLibrary(m);return 0;
}
