/* Own SDK texture LockRect roundtrip; no game code or pixels. */
#include <string.h>
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <d3d9.h>
#include <ddraw.h>
#include <stdio.h>
typedef IDirect3D9*(WINAPI *Create)(UINT);
int main(void){
 HMODULE m=LoadLibraryExA("d3d9.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!m)return 2;
 Create create=(Create)GetProcAddress(m,"Direct3DCreate9");IDirect3D9 *root=create?create(D3D_SDK_VERSION):NULL;if(!root)return 3;
 WNDCLASSW wc={0};wc.lpfnWndProc=DefWindowProcW;wc.hInstance=GetModuleHandleW(NULL);wc.lpszClassName=L"RBO texture feasibility";
 if(!RegisterClassW(&wc))return 4;
 HWND w=CreateWindowW(wc.lpszClassName,L"RBO texture feasibility",WS_OVERLAPPEDWINDOW,0,0,128,128,NULL,NULL,wc.hInstance,NULL);if(!w)return 5;
 D3DPRESENT_PARAMETERS p={0};p.Windowed=TRUE;p.SwapEffect=D3DSWAPEFFECT_DISCARD;p.hDeviceWindow=w;p.BackBufferWidth=640;p.BackBufferHeight=480;p.BackBufferFormat=D3DFMT_X8R8G8B8;p.BackBufferCount=1;
 IDirect3DDevice9 *device=NULL;HRESULT created=IDirect3D9_CreateDevice(root,0,D3DDEVTYPE_HAL,w,D3DCREATE_SOFTWARE_VERTEXPROCESSING,&p,&device);
 if(FAILED(created))return 6;
 const struct {D3DFORMAT format;DWORD flags,bits,r,g,b,a;} candidates[]={
  {D3DFMT_A8R8G8B8,DDPF_RGB|DDPF_ALPHAPIXELS,32,0xff0000,0xff00,0xff,0xff000000},
  {D3DFMT_X8R8G8B8,DDPF_RGB,32,0xff0000,0xff00,0xff,0},
  {D3DFMT_R5G6B5,DDPF_RGB,16,0xf800,0x7e0,0x1f,0},
  {D3DFMT_X1R5G5B5,DDPF_RGB,16,0x7c00,0x3e0,0x1f,0},
  {D3DFMT_A1R5G5B5,DDPF_RGB|DDPF_ALPHAPIXELS,16,0x7c00,0x3e0,0x1f,0x8000},
  {D3DFMT_A4R4G4B4,DDPF_RGB|DDPF_ALPHAPIXELS,16,0xf00,0xf0,0xf,0xf000}
 };
 printf("{\"pointer_bytes\":%u,\"formats\":[",(unsigned)sizeof(void*));
 for(unsigned i=0;i<sizeof(candidates)/sizeof(candidates[0]);i++){
  HRESULT support=IDirect3D9_CheckDeviceFormat(root,0,D3DDEVTYPE_HAL,D3DFMT_X8R8G8B8,0,D3DRTYPE_TEXTURE,candidates[i].format);
  IDirect3DTexture9 *texture=NULL;HRESULT allocation=IDirect3DDevice9_CreateTexture(device,256,256,1,0,candidates[i].format,D3DPOOL_MANAGED,&texture,NULL);
  D3DSURFACE_DESC desc={0};HRESULT described=texture?IDirect3DTexture9_GetLevelDesc(texture,0,&desc):E_FAIL;
  DDPIXELFORMAT pf={0};pf.dwSize=sizeof(pf);pf.dwFlags=candidates[i].flags;pf.dwRGBBitCount=candidates[i].bits;
  pf.dwRBitMask=candidates[i].r;pf.dwGBitMask=candidates[i].g;pf.dwBBitMask=candidates[i].b;pf.dwRGBAlphaBitMask=candidates[i].a;
  printf("%s{\"format\":%u,\"support\":%lu,\"allocated\":%lu,\"described\":%lu,\"actual_format\":%u,\"dimensions\":[%u,%u],\"native_description_hex\":\"",i?",":"",(unsigned)candidates[i].format,(DWORD)support,(DWORD)allocation,(DWORD)described,(unsigned)desc.Format,desc.Width,desc.Height);
  for(unsigned j=0;j<sizeof(desc);j++)printf("%02x",((unsigned char*)&desc)[j]);printf("\",\"pixel_format_hex\":\"");
  for(unsigned j=0;j<sizeof(pf);j++)printf("%02x",((unsigned char*)&pf)[j]);printf("\"}");
  if(texture)IDirect3DTexture9_Release(texture);
 }
 puts("],\"lock_cases\":[");
 for(unsigned k=0;k<6;k++) for(unsigned f=0;f<2;f++) {
  DWORD flags=f?0x4800:0; IDirect3DTexture9 *texture=NULL;
  HRESULT made=IDirect3DDevice9_CreateTexture(device,7,5,1,0,candidates[k].format,D3DPOOL_MANAGED,&texture,NULL);
  D3DLOCKED_RECT locked={0},readback={0};
  HRESULT first=texture?IDirect3DTexture9_LockRect(texture,0,&locked,NULL,flags):E_FAIL;
  HRESULT unlock=E_FAIL,second=E_FAIL,unread=E_FAIL;int matches=0;
  unsigned bytes=candidates[k].bits/8; int pitch=locked.Pitch;
  if(SUCCEEDED(first)) {
   if(!locked.pBits || pitch<(int)(7*bytes))return 7;
   for(unsigned y=0;y<5;y++)for(unsigned x=0;x<7*bytes;x++)
    ((unsigned char*)locked.pBits)[y*pitch+x]=(unsigned char)(y*37+x*11+19);
   unlock=IDirect3DTexture9_UnlockRect(texture,0);
   second=IDirect3DTexture9_LockRect(texture,0,&readback,NULL,D3DLOCK_READONLY);
   if(SUCCEEDED(second)) {
    matches=1;
    if(!readback.pBits || readback.Pitch<(int)(7*bytes))return 8;
    for(unsigned y=0;y<5;y++)for(unsigned x=0;x<7*bytes;x++)
     if(((unsigned char*)readback.pBits)[y*readback.Pitch+x]!=(unsigned char)(y*37+x*11+19))matches=0;
    unread=IDirect3DTexture9_UnlockRect(texture,0);
   }
  }
  printf("%s{\"format\":%u,\"flags\":%lu,\"created\":%lu,\"locked\":%lu,\"pitch\":%d,\"unlocked\":%lu,\"read_locked\":%lu,\"read_unlocked\":%lu,\"matched\":%d}",k||f?",":"",(unsigned)candidates[k].format,flags,(DWORD)made,(DWORD)first,pitch,(DWORD)unlock,(DWORD)second,(DWORD)unread,matches);
  if(texture)IDirect3DTexture9_Release(texture);
 }
 puts("]}");IDirect3DDevice9_Release(device);IDirect3D9_Release(root);DestroyWindow(w);UnregisterClassW(wc.lpszClassName,wc.hInstance);FreeLibrary(m);return 0;
}
