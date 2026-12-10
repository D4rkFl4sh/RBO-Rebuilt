/* Independent SDK matrix/viewport setter and readback oracle. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <d3d9.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>
typedef IDirect3D9*(WINAPI *Create)(UINT);
int main(void){
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,SetTransform)/sizeof(void*)==44,"transform slot");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,GetTransform)/sizeof(void*)==45,"transform getter slot");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,SetViewport)/sizeof(void*)==47,"viewport slot");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,GetViewport)/sizeof(void*)==48,"viewport getter slot");
 _Static_assert(sizeof(D3DMATRIX)==64&&sizeof(D3DVIEWPORT9)==24,"state structure sizes");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,SetRenderState)/sizeof(void*)==57,"render setter");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,GetRenderState)/sizeof(void*)==58,"render getter");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,SetTexture)/sizeof(void*)==65,"texture setter");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,GetTexture)/sizeof(void*)==64,"texture getter");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,SetTextureStageState)/sizeof(void*)==67,"stage setter");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,GetTextureStageState)/sizeof(void*)==66,"stage getter");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,SetSamplerState)/sizeof(void*)==69,"sampler setter");
 _Static_assert(offsetof(IDirect3DDevice9Vtbl,GetSamplerState)/sizeof(void*)==68,"sampler getter");
 _Static_assert(offsetof(D3DCAPS9,TextureCaps)==60,"perspective caps offset");
 _Static_assert(D3DRS_ALPHATESTENABLE==15 && D3DRS_ALPHAREF==24,"queued alpha state selectors");
 HMODULE m=LoadLibraryExA("d3d9.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!m)return 2;
 Create create=(Create)GetProcAddress(m,"Direct3DCreate9");IDirect3D9 *root=create?create(D3D_SDK_VERSION):NULL;if(!root)return 3;
 WNDCLASSW wc={0};wc.lpfnWndProc=DefWindowProcW;wc.hInstance=GetModuleHandleW(NULL);wc.lpszClassName=L"RBO state feasibility";if(!RegisterClassW(&wc))return 4;
 HWND w=CreateWindowW(wc.lpszClassName,L"RBO state feasibility",WS_OVERLAPPEDWINDOW,0,0,128,128,NULL,NULL,wc.hInstance,NULL);if(!w)return 5;
 D3DPRESENT_PARAMETERS p={0};p.Windowed=TRUE;p.SwapEffect=D3DSWAPEFFECT_DISCARD;p.hDeviceWindow=w;p.BackBufferWidth=640;p.BackBufferHeight=480;p.BackBufferFormat=D3DFMT_X8R8G8B8;p.BackBufferCount=1;
 IDirect3DDevice9 *device=NULL;if(FAILED(IDirect3D9_CreateDevice(root,0,D3DDEVTYPE_HAL,w,D3DCREATE_SOFTWARE_VERTEXPROCESSING,&p,&device)))return 6;
 puts("[");char kind;unsigned index=0;
 while(scanf(" %c",&kind)==1){
  DWORD values[16]={0},actual[16]={0};unsigned selector=0,n=kind=='T'?16:kind=='V'?6:1;
  if(kind!='T'&&kind!='V'&&kind!='R'&&kind!='N'&&kind!='B'&&kind!='S')return 7;
  if((kind=='T'||kind=='B'||kind=='S')&&scanf("%u",&selector)!=1)return 8;
  for(unsigned i=0;i<n;i++)if(scanf("%lu",&values[i])!=1)return 9;
  HRESULT set,get;
  if(kind=='T'){
   D3DTRANSFORMSTATETYPE native=selector==1?D3DTS_WORLD:selector==2?D3DTS_VIEW:D3DTS_PROJECTION;
   set=IDirect3DDevice9_SetTransform(device,native,(D3DMATRIX*)values);get=IDirect3DDevice9_GetTransform(device,native,(D3DMATRIX*)actual);
  }else if(kind=='V'){set=IDirect3DDevice9_SetViewport(device,(D3DVIEWPORT9*)values);get=IDirect3DDevice9_GetViewport(device,(D3DVIEWPORT9*)actual);}
  else if(kind=='B'){
   if(selector==4){D3DCAPS9 caps={0};get=IDirect3DDevice9_GetDeviceCaps(device,&caps);if(values[0]!=1)return 12;actual[0]=(caps.TextureCaps&D3DPTEXTURECAPS_PERSPECTIVE)!=0;set=actual[0]?S_OK:E_FAIL;}
   else if(selector==19&&values[0]==12){
    set=IDirect3DDevice9_SetRenderState(device,D3DRS_SRCBLEND,D3DBLEND_SRCALPHA);if(FAILED(set))return 13;
    set=IDirect3DDevice9_SetRenderState(device,D3DRS_DESTBLEND,D3DBLEND_INVSRCALPHA);
    get=IDirect3DDevice9_GetRenderState(device,D3DRS_SRCBLEND,&actual[0]);if(FAILED(get))return 14;
    get=IDirect3DDevice9_GetRenderState(device,D3DRS_DESTBLEND,&actual[1]);n=2;
   }else{set=IDirect3DDevice9_SetRenderState(device,(D3DRENDERSTATETYPE)selector,values[0]);get=IDirect3DDevice9_GetRenderState(device,(D3DRENDERSTATETYPE)selector,&actual[0]);}
  }else if(kind=='S'){
   if(selector==12){
    set=IDirect3DDevice9_SetSamplerState(device,0,D3DSAMP_ADDRESSU,values[0]);if(FAILED(set))return 15;
    set=IDirect3DDevice9_SetSamplerState(device,0,D3DSAMP_ADDRESSV,values[0]);
    get=IDirect3DDevice9_GetSamplerState(device,0,D3DSAMP_ADDRESSU,&actual[0]);if(FAILED(get))return 16;
    get=IDirect3DDevice9_GetSamplerState(device,0,D3DSAMP_ADDRESSV,&actual[1]);n=2;
   }else if(selector==16||selector==17){
    D3DSAMPLERSTATETYPE sampler=selector==16?D3DSAMP_MAGFILTER:D3DSAMP_MINFILTER;
    set=IDirect3DDevice9_SetSamplerState(device,0,sampler,values[0]);get=IDirect3DDevice9_GetSamplerState(device,0,sampler,&actual[0]);
   }else{set=IDirect3DDevice9_SetTextureStageState(device,0,(D3DTEXTURESTAGESTATETYPE)selector,values[0]);get=IDirect3DDevice9_GetTextureStageState(device,0,(D3DTEXTURESTAGESTATETYPE)selector,&actual[0]);}
  }
  else if(kind=='R'){if(values[0]!=0)return 10;set=IDirect3DDevice9_SetRenderState(device,D3DRS_STENCILENABLE,FALSE);get=IDirect3DDevice9_GetRenderState(device,D3DRS_STENCILENABLE,&actual[0]);}
  else{if(values[0]!=0)return 11;IDirect3DBaseTexture9 *texture=NULL;set=IDirect3DDevice9_SetTexture(device,0,NULL);get=IDirect3DDevice9_GetTexture(device,0,&texture);actual[0]=texture!=NULL;if(texture)IDirect3DBaseTexture9_Release(texture);}
  printf("%s{\"set\":%lu,\"get\":%lu,\"values\":[",index++?",":"",(DWORD)set,(DWORD)get);
  for(unsigned i=0;i<n;i++)printf("%s%lu",i?",":"",actual[i]);puts("]}");
 }
 puts("]");IDirect3DDevice9_Release(device);IDirect3D9_Release(root);DestroyWindow(w);UnregisterClassW(wc.lpszClassName,wc.hInstance);FreeLibrary(m);return 0;
}
