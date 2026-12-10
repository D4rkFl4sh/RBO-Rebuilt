/* Own SDK depth-surface/attachment feasibility. Hidden window, DDSCL_NORMAL. */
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
 WNDCLASSW wc={0};wc.lpfnWndProc=DefWindowProcW;wc.hInstance=GetModuleHandleW(NULL);wc.lpszClassName=L"RBO depth feasibility";
 if(!RegisterClassW(&wc))return 4;
 HWND w=CreateWindowW(wc.lpszClassName,L"RBO depth feasibility",WS_OVERLAPPEDWINDOW,0,0,128,128,NULL,NULL,wc.hInstance,NULL);if(!w)return 5;
 HRESULT coop=IDirectDraw7_SetCooperativeLevel(dd,w,DDSCL_NORMAL);
 DDSURFACEDESC2 d={0};d.dwSize=sizeof(d);d.dwFlags=DDSD_CAPS|DDSD_WIDTH|DDSD_HEIGHT;d.dwWidth=640;d.dwHeight=480;
 d.ddsCaps.dwCaps=DDSCAPS_OFFSCREENPLAIN|DDSCAPS_3DDEVICE;
 IDirectDrawSurface7 *render=NULL,*depth=NULL;HRESULT rc=IDirectDraw7_CreateSurface(dd,&d,&render,NULL);
 d.dwFlags|=DDSD_PIXELFORMAT;d.ddsCaps.dwCaps=DDSCAPS_ZBUFFER|DDSCAPS_VIDEOMEMORY;
 d.ddpfPixelFormat.dwSize=sizeof(DDPIXELFORMAT);d.ddpfPixelFormat.dwFlags=DDPF_ZBUFFER;d.ddpfPixelFormat.dwZBufferBitDepth=16;d.ddpfPixelFormat.dwZBitMask=0xffff;
 HRESULT dc=IDirectDraw7_CreateSurface(dd,&d,&depth,NULL);
 HRESULT attach=(render&&depth)?IDirectDrawSurface7_AddAttachedSurface(render,depth):E_FAIL;
 DDSURFACEDESC2 actual={0};actual.dwSize=sizeof(actual);HRESULT desc=depth?IDirectDrawSurface7_GetSurfaceDesc(depth,&actual):E_FAIL;
 printf("{\"pointer_bytes\":%u,\"cooperation\":%lu,\"render_created\":%lu,\"depth_created\":%lu,\"attached\":%lu,\"described\":%lu,\"descriptor_hex\":\"",(unsigned)sizeof(void*),(DWORD)coop,(DWORD)rc,(DWORD)dc,(DWORD)attach,(DWORD)desc);
 for(unsigned i=0;i<sizeof(actual);i++)printf("%02x",((unsigned char*)&actual)[i]);puts("\"}");
 if(render)IDirectDrawSurface7_Release(render);if(depth)IDirectDrawSurface7_Release(depth);IDirectDraw7_Release(dd);
 DestroyWindow(w);UnregisterClassW(wc.lpszClassName,wc.hInstance);FreeLibrary(m);return 0;
}
