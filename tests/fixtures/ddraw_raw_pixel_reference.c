/* Own legacy SDK raw RGB32 pixel experiment, no game code/assets. */
#define INITGUID
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <ddraw.h>
#include <d3d.h>
#include <stdio.h>
typedef HRESULT(WINAPI *Create)(GUID*,void**,REFIID,IUnknown*);
typedef struct {float x,y,z,rhw;DWORD color;} V;
int main(void){
 HMODULE m=LoadLibraryExA("ddraw.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!m)return 2;
 Create create=(Create)GetProcAddress(m,"DirectDrawCreateEx");IDirectDraw7 *dd=NULL;if(!create||FAILED(create(NULL,(void**)&dd,&IID_IDirectDraw7,NULL)))return 3;
 HWND w=CreateWindowExW(0,L"STATIC",L"RBO own legacy pixel fixture",WS_OVERLAPPEDWINDOW,0,0,640,480,NULL,NULL,NULL,NULL);if(!w)return 4;
 HRESULT coop=IDirectDraw7_SetCooperativeLevel(dd,w,DDSCL_NORMAL);IDirect3D7 *d3d=NULL;
 HRESULT query=IDirectDraw7_QueryInterface(dd,&IID_IDirect3D7,(void**)&d3d);
 if(FAILED(query)){printf("{\"pointer_bytes\":%u,\"query\":%lu}\n",(unsigned)sizeof(void*),(DWORD)query);IDirectDraw7_Release(dd);DestroyWindow(w);FreeLibrary(m);return 0;}
 DDSURFACEDESC2 desc={0};desc.dwSize=sizeof(desc);desc.dwFlags=DDSD_WIDTH|DDSD_HEIGHT|DDSD_CAPS;desc.dwWidth=640;desc.dwHeight=480;desc.ddsCaps.dwCaps=DDSCAPS_OFFSCREENPLAIN|DDSCAPS_3DDEVICE;
 IDirectDrawSurface7 *surface=NULL;HRESULT made=IDirectDraw7_CreateSurface(dd,&desc,&surface,NULL);if(FAILED(made))return 5;
 IDirect3DDevice7 *d=NULL;HRESULT device=IDirect3D7_CreateDevice(d3d,&IID_IDirect3DHALDevice,surface,&d);
 if(FAILED(device)){printf("{\"query\":%lu,\"device\":%lu}\n",(DWORD)query,(DWORD)device);return 6;}
 D3DVIEWPORT7 vp={0};vp.dwWidth=640;vp.dwHeight=480;vp.dvMaxZ=1;HRESULT viewport=IDirect3DDevice7_SetViewport(d,&vp);
 IDirect3DDevice7_SetRenderState(d,D3DRENDERSTATE_ZENABLE,FALSE);IDirect3DDevice7_SetRenderState(d,D3DRENDERSTATE_LIGHTING,FALSE);IDirect3DDevice7_SetRenderState(d,D3DRENDERSTATE_ALPHABLENDENABLE,FALSE);IDirect3DDevice7_SetRenderState(d,D3DRENDERSTATE_CULLMODE,D3DCULL_NONE);
 IDirect3DDevice7_SetTextureStageState(d,0,D3DTSS_COLOROP,D3DTOP_SELECTARG1);IDirect3DDevice7_SetTextureStageState(d,0,D3DTSS_COLORARG1,D3DTA_DIFFUSE);
 HRESULT clear=IDirect3DDevice7_Clear(d,0,NULL,D3DCLEAR_TARGET,0,1,0),begin=IDirect3DDevice7_BeginScene(d);
 V v[4]={{100,100,0,1,0xff000000},{132,100,0,1,0xff000000},{100,132,0,1,0xff000000},{132,132,0,1,0xff000000}};
 HRESULT draw=IDirect3DDevice7_DrawPrimitive(d,D3DPT_TRIANGLESTRIP,D3DFVF_XYZRHW|D3DFVF_DIFFUSE,v,4,0),end=IDirect3DDevice7_EndScene(d);
 DDSURFACEDESC2 pixels={0};pixels.dwSize=sizeof(pixels);HRESULT lock=IDirectDrawSurface7_Lock(surface,NULL,&pixels,0x4800,NULL);DWORD outside=0,inside=0;
 if(SUCCEEDED(lock)&&pixels.lpSurface&&pixels.lPitch>=640*4&&pixels.ddpfPixelFormat.dwRGBBitCount==32){outside=((DWORD*)pixels.lpSurface)[0];inside=((DWORD*)((BYTE*)pixels.lpSurface+110*pixels.lPitch))[110];}
 HRESULT unlocked=SUCCEEDED(lock)?IDirectDrawSurface7_Unlock(surface,NULL):E_FAIL;
 printf("{\"pointer_bytes\":%u,\"query\":%lu,\"device\":%lu,\"viewport\":%lu,\"clear\":%lu,\"begin\":%lu,\"draw\":%lu,\"end\":%lu,\"lock\":%lu,\"unlock\":%lu,\"outside\":%lu,\"inside\":%lu,\"bits\":%lu,\"alpha_mask\":%lu}\n",(unsigned)sizeof(void*),(DWORD)query,(DWORD)device,(DWORD)viewport,(DWORD)clear,(DWORD)begin,(DWORD)draw,(DWORD)end,(DWORD)lock,(DWORD)unlocked,outside,inside,pixels.ddpfPixelFormat.dwRGBBitCount,pixels.ddpfPixelFormat.dwRGBAlphaBitMask);
 IDirect3DDevice7_Release(d);IDirectDrawSurface7_Release(surface);IDirect3D7_Release(d3d);IDirectDraw7_Release(dd);DestroyWindow(w);FreeLibrary(m);return 0;
}
