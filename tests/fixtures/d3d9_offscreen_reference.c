/* Own SDK render target/readback reference, no game code or pixels. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <d3d9.h>
#include <stdio.h>
#include <stddef.h>
typedef IDirect3D9*(WINAPI *Create)(UINT);
int main(void){
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,CreateRenderTarget)/sizeof(void*)==28,"Create RT");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,SetRenderTarget)/sizeof(void*)==37,"Set RT");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,GetRenderTargetData)/sizeof(void*)==32,"Readback");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,CreateOffscreenPlainSurface)/sizeof(void*)==36,"Staging");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,UpdateSurface)/sizeof(void*)==30,"Upload surface");
 _Static_assert(offsetof(IDirect3DSurface9Vtbl,LockRect)/sizeof(void*)==13,"Lock surface");
 _Static_assert(offsetof(IDirect3DSurface9Vtbl,UnlockRect)/sizeof(void*)==14,"Unlock surface");
 HMODULE m=LoadLibraryExA("d3d9.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!m)return 2;
 Create create=(Create)GetProcAddress(m,"Direct3DCreate9");IDirect3D9 *root=create?create(D3D_SDK_VERSION):NULL;if(!root)return 3;
 HWND w=CreateWindowExW(0,L"STATIC",L"RBO own offscreen fixture",WS_OVERLAPPEDWINDOW,0,0,640,480,NULL,NULL,NULL,NULL);if(!w)return 4;
 D3DPRESENT_PARAMETERS p={0};p.Windowed=TRUE;p.SwapEffect=D3DSWAPEFFECT_DISCARD;p.hDeviceWindow=w;p.BackBufferWidth=640;p.BackBufferHeight=480;p.BackBufferFormat=D3DFMT_X8R8G8B8;p.BackBufferCount=1;
 IDirect3DDevice9 *device=NULL;HRESULT made=IDirect3D9_CreateDevice(root,0,D3DDEVTYPE_HAL,w,D3DCREATE_SOFTWARE_VERTEXPROCESSING,&p,&device);if(FAILED(made))return 5;
 IDirect3DSurface9 *main=NULL,*rt=NULL,*stage=NULL;D3DLOCKED_RECT lock={0};
 HRESULT get=IDirect3DDevice9_GetRenderTarget(device,0,&main);
 HRESULT allocated=IDirect3DDevice9_CreateRenderTarget(device,640,480,D3DFMT_X8R8G8B8,D3DMULTISAMPLE_NONE,0,FALSE,&rt,NULL);
 HRESULT staging=IDirect3DDevice9_CreateOffscreenPlainSurface(device,640,480,D3DFMT_X8R8G8B8,D3DPOOL_SYSTEMMEM,&stage,NULL);
 HRESULT bound=rt?IDirect3DDevice9_SetRenderTarget(device,0,rt):E_FAIL;
 HRESULT clear=IDirect3DDevice9_Clear(device,0,NULL,D3DCLEAR_TARGET,0xff123456,1.0f,0);
 HRESULT read=rt&&stage?IDirect3DDevice9_GetRenderTargetData(device,rt,stage):E_FAIL;
 HRESULT locked=stage?IDirect3DSurface9_LockRect(stage,&lock,NULL,0x4800):E_FAIL;
 int matched=0;HRESULT unlocked=E_FAIL,updated=E_FAIL;
 if(SUCCEEDED(locked)){
  if(lock.Pitch<640*4 || !lock.pBits)return 6;matched=1;
  for(unsigned y=0;y<480;y++)for(unsigned x=0;x<640;x++)if((((DWORD*)((char*)lock.pBits+y*lock.Pitch))[x]&0xffffff)!=0x123456)matched=0;
  ((DWORD*)lock.pBits)[0]=0xffabcdef;
  unlocked=IDirect3DSurface9_UnlockRect(stage);
  updated=IDirect3DDevice9_UpdateSurface(device,stage,NULL,rt,NULL);
 }
 HRESULT restored=main?IDirect3DDevice9_SetRenderTarget(device,0,main):E_FAIL;
 ULONG sr=stage?IDirect3DSurface9_Release(stage):0,rr=rt?IDirect3DSurface9_Release(rt):0;if(main)IDirect3DSurface9_Release(main);
 ULONG dr=IDirect3DDevice9_Release(device),ar=IDirect3D9_Release(root);DestroyWindow(w);FreeLibrary(m);
 printf("{\"pointer_bytes\":%u,\"get\":%lu,\"allocated\":%lu,\"staging\":%lu,\"bound\":%lu,\"clear\":%lu,\"read\":%lu,\"locked\":%lu,\"pitch\":%d,\"matched\":%d,\"unlocked\":%lu,\"updated\":%lu,\"restored\":%lu,\"releases\":[%lu,%lu,%lu,%lu]}\n",(unsigned)sizeof(void*),(DWORD)get,(DWORD)allocated,(DWORD)staging,(DWORD)bound,(DWORD)clear,(DWORD)read,(DWORD)locked,lock.Pitch,matched,(DWORD)unlocked,(DWORD)updated,(DWORD)restored,sr,rr,dr,ar);
 return 0;
}
