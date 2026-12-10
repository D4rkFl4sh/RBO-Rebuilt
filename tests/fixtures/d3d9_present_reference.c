/* Own D3D9 presentation slot/geometry contract; no game assets. */
#include <stddef.h>
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <d3d9.h>
#include <stdio.h>
typedef IDirect3D9*(WINAPI *Create)(UINT);
typedef struct {float x,y,z,rhw;DWORD diffuse,specular;float u,v;} Vertex;
int main(void){
 HMODULE m=LoadLibraryExA("d3d9.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!m)return 2;
 Create create=(Create)GetProcAddress(m,"Direct3DCreate9");IDirect3D9 *root=create?create(D3D_SDK_VERSION):NULL;if(!root)return 3;
 WNDCLASSW wc={0};wc.lpfnWndProc=DefWindowProcW;wc.hInstance=GetModuleHandleW(NULL);wc.lpszClassName=L"RBO perspective contract";if(!RegisterClassW(&wc))return 4;
 HWND w=CreateWindowW(wc.lpszClassName,L"RBO perspective contract",WS_POPUP,0,0,64,64,NULL,NULL,wc.hInstance,NULL);if(!w)return 5;
 D3DPRESENT_PARAMETERS p={0};p.Windowed=TRUE;p.SwapEffect=D3DSWAPEFFECT_COPY;p.hDeviceWindow=w;p.BackBufferWidth=p.BackBufferHeight=64;p.BackBufferFormat=D3DFMT_X8R8G8B8;p.BackBufferCount=1;
 IDirect3DDevice9 *d=NULL;if(FAILED(IDirect3D9_CreateDevice(root,0,D3DDEVTYPE_HAL,w,D3DCREATE_SOFTWARE_VERTEXPROCESSING,&p,&d)))return 6;
 D3DCAPS9 caps={0};if(FAILED(IDirect3DDevice9_GetDeviceCaps(d,&caps)))return 7;
 IDirect3DTexture9 *t=NULL;if(FAILED(IDirect3DDevice9_CreateTexture(d,64,64,1,0,D3DFMT_X8R8G8B8,D3DPOOL_MANAGED,&t,NULL)))return 8;
 D3DLOCKED_RECT lock={0};if(FAILED(IDirect3DTexture9_LockRect(t,0,&lock,NULL,0)))return 9;
 for(unsigned y=0;y<64;y++)for(unsigned x=0;x<64;x++)((DWORD*)((BYTE*)lock.pBits+y*lock.Pitch))[x]=0xff000000|(x<<16)|(y<<8);
 if(FAILED(IDirect3DTexture9_UnlockRect(t,0)))return 10;
 if(FAILED(IDirect3DDevice9_SetTexture(d,0,(IDirect3DBaseTexture9*)t)))return 11;
 if(FAILED(IDirect3DDevice9_SetSamplerState(d,0,D3DSAMP_MINFILTER,D3DTEXF_POINT))||FAILED(IDirect3DDevice9_SetSamplerState(d,0,D3DSAMP_MAGFILTER,D3DTEXF_POINT)))return 12;
 IDirect3DDevice9_SetRenderState(d,D3DRS_LIGHTING,FALSE);IDirect3DDevice9_SetRenderState(d,D3DRS_ZENABLE,FALSE);IDirect3DDevice9_SetRenderState(d,D3DRS_CULLMODE,D3DCULL_NONE);
 IDirect3DDevice9_SetTextureStageState(d,0,D3DTSS_COLOROP,D3DTOP_SELECTARG1);IDirect3DDevice9_SetTextureStageState(d,0,D3DTSS_COLORARG1,D3DTA_TEXTURE);
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,DrawIndexedPrimitiveUP)/sizeof(void*)==84,"indexed UP slot");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,SetFVF)/sizeof(void*)==89,"FVF slot");
 _Static_assert(sizeof(Vertex)==32,"source-compatible vertex");
 IDirect3DDevice9_SetFVF(d,0x1c4);
 Vertex v[4]={{0,0,0,1,0xffffffff,0,0,0},{64,0,0,1,0xffffffff,0,1,0},{0,64,0,1,0xffffffff,0,0,1},{64,64,0,1,0xffffffff,0,1,1}};WORD indices[4]={0,1,2,3};
 HRESULT clear=IDirect3DDevice9_Clear(d,0,NULL,D3DCLEAR_TARGET,0xff000000,1,0),begin=IDirect3DDevice9_BeginScene(d);
 HRESULT draw=IDirect3DDevice9_DrawIndexedPrimitiveUP(d,D3DPT_TRIANGLESTRIP,0,4,2,indices,D3DFMT_INDEX16,v,sizeof(Vertex)),end=IDirect3DDevice9_EndScene(d);
 IDirect3DSurface9 *target=NULL,*readback=NULL;
 if(FAILED(IDirect3DDevice9_GetRenderTarget(d,0,&target)))return 13;
 if(FAILED(IDirect3DDevice9_CreateOffscreenPlainSurface(d,64,64,D3DFMT_X8R8G8B8,D3DPOOL_SYSTEMMEM,&readback,NULL)))return 14;
 HRESULT copied=IDirect3DDevice9_GetRenderTargetData(d,target,readback);if(FAILED(copied))return 15;
 if(FAILED(IDirect3DSurface9_LockRect(readback,&lock,NULL,D3DLOCK_READONLY)))return 16;
 DWORD pixel=((DWORD*)((BYTE*)lock.pBits+16*lock.Pitch))[24];IDirect3DSurface9_UnlockRect(readback);
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,Present)/sizeof(void*)==17,"Present slot");
 HRESULT presented=IDirect3DDevice9_Present(d,NULL,NULL,NULL,NULL);if(FAILED(presented))return 17;
 if(FAILED(IDirect3DDevice9_GetRenderTargetData(d,target,readback)))return 18;
 if(FAILED(IDirect3DSurface9_LockRect(readback,&lock,NULL,D3DLOCK_READONLY)))return 19;
 DWORD after=((DWORD*)((BYTE*)lock.pBits+16*lock.Pitch))[24];IDirect3DSurface9_UnlockRect(readback);if(after!=pixel)return 20;
 printf("{\"pointer_bytes\":%u,\"perspective_cap\":%s,\"clear\":%lu,\"begin\":%lu,\"draw\":%lu,\"end\":%lu,\"copied\":%lu,\"red\":%lu,\"green\":%lu}\n",(unsigned)sizeof(void*),(caps.TextureCaps&D3DPTEXTURECAPS_PERSPECTIVE)?"true":"false",(DWORD)clear,(DWORD)begin,(DWORD)draw,(DWORD)end,(DWORD)copied,(pixel>>16)&255,(pixel>>8)&255);
 IDirect3DSurface9_Release(readback);IDirect3DSurface9_Release(target);IDirect3DDevice9_SetTexture(d,0,NULL);IDirect3DTexture9_Release(t);IDirect3DDevice9_Release(d);IDirect3D9_Release(root);DestroyWindow(w);UnregisterClassW(wc.lpszClassName,wc.hInstance);FreeLibrary(m);return 0;
}
