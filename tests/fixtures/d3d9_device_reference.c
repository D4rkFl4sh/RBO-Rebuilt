/* Own x64-native fixed-pipeline feasibility probe, hidden disposable window. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <d3d9.h>
#include <ddraw.h>
#include <stddef.h>
#include <stdio.h>
typedef IDirect3D9*(WINAPI *Create)(UINT);
int main(void){
    HMODULE module=LoadLibraryExA("d3d9.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!module)return 2;
    Create create=(Create)GetProcAddress(module,"Direct3DCreate9");IDirect3D9 *d3d=create?create(D3D_SDK_VERSION):NULL;if(!d3d)return 3;
    WNDCLASSW klass={0};klass.lpfnWndProc=DefWindowProcW;klass.hInstance=GetModuleHandleW(NULL);klass.lpszClassName=L"RBO native graphics feasibility";
    if(!RegisterClassW(&klass))return 4;
    HWND window=CreateWindowW(klass.lpszClassName,L"RBO native graphics feasibility",WS_OVERLAPPEDWINDOW,0,0,128,128,NULL,NULL,klass.hInstance,NULL);if(!window)return 5;
    D3DPRESENT_PARAMETERS p={0};p.Windowed=TRUE;p.SwapEffect=D3DSWAPEFFECT_DISCARD;p.hDeviceWindow=window;p.BackBufferWidth=640;p.BackBufferHeight=480;p.BackBufferFormat=D3DFMT_X8R8G8B8;p.BackBufferCount=1;p.EnableAutoDepthStencil=TRUE;p.AutoDepthStencilFormat=D3DFMT_D16;
    _Static_assert(offsetof(IDirect3DDevice9Vtbl,GetDepthStencilSurface)/sizeof(void*)==40,"depth getter slot");
    _Static_assert(offsetof(IDirect3D9Vtbl,CreateDevice)/sizeof(void*)==16,"CreateDevice slot");
    _Static_assert(offsetof(IDirect3DDevice9Vtbl,GetRenderTarget)/sizeof(void*)==38,"GetRenderTarget slot");
    _Static_assert(offsetof(IDirect3DSurface9Vtbl,GetDesc)/sizeof(void*)==12,"GetDesc slot");
    _Static_assert(sizeof(D3DSURFACE_DESC)==32,"target descriptor size");
    _Static_assert(offsetof(D3DPRESENT_PARAMETERS,hDeviceWindow)==(sizeof(void*)==8?32:28),"window offset");
    _Static_assert(sizeof(D3DPRESENT_PARAMETERS)==(sizeof(void*)==8?64:56),"present size");
    D3DCAPS9 caps={0};IDirect3DDevice9 *device=NULL;
    HRESULT capabilities=IDirect3D9_GetDeviceCaps(d3d,D3DADAPTER_DEFAULT,D3DDEVTYPE_HAL,&caps);
    HRESULT created=IDirect3D9_CreateDevice(d3d,D3DADAPTER_DEFAULT,D3DDEVTYPE_HAL,window,D3DCREATE_SOFTWARE_VERTEXPROCESSING,&p,&device);
    HRESULT clear=device?IDirect3DDevice9_Clear(device,0,NULL,D3DCLEAR_TARGET|D3DCLEAR_ZBUFFER,0xff000000,1.0f,0):E_FAIL;
    IDirect3DSurface9 *bound_depth=NULL;HRESULT bound_get=device?IDirect3DDevice9_GetDepthStencilSurface(device,&bound_depth):E_FAIL;
    D3DSURFACE_DESC bound_desc={0};HRESULT bound_described=bound_depth?IDirect3DSurface9_GetDesc(bound_depth,&bound_desc):E_FAIL;
    if(bound_depth)IDirect3DSurface9_Release(bound_depth);
    IDirect3DSurface9 *target=NULL;HRESULT target_get=device?IDirect3DDevice9_GetRenderTarget(device,0,&target):E_FAIL;
    D3DSURFACE_DESC target_desc={0};HRESULT target_described=target?IDirect3DSurface9_GetDesc(target,&target_desc):E_FAIL;
    if(target)IDirect3DSurface9_Release(target);
    printf("{\"pointer_bytes\":%u,\"capabilities\":%lu,\"created\":%lu,\"clear\":%lu,\"max_texture_width\":%lu,\"max_texture_height\":%lu,\"device_caps\":%lu,\"vertex_shader\":%lu,\"pixel_shader\":%lu,\"windowed\":true,\"caps_hex\":\"",(unsigned)sizeof(void*),(DWORD)capabilities,(DWORD)created,(DWORD)clear,caps.MaxTextureWidth,caps.MaxTextureHeight,caps.DevCaps,caps.VertexShaderVersion,caps.PixelShaderVersion);
    HRESULT depth_format=IDirect3D9_CheckDeviceFormat(d3d,D3DADAPTER_DEFAULT,D3DDEVTYPE_HAL,D3DFMT_X8R8G8B8,D3DUSAGE_DEPTHSTENCIL,D3DRTYPE_SURFACE,D3DFMT_D16);
    HRESULT depth_match=IDirect3D9_CheckDepthStencilMatch(d3d,D3DADAPTER_DEFAULT,D3DDEVTYPE_HAL,D3DFMT_X8R8G8B8,D3DFMT_X8R8G8B8,D3DFMT_D16);
    _Static_assert(sizeof(DDPIXELFORMAT)==32,"pixel format size");
    _Static_assert(offsetof(DDPIXELFORMAT,dwZBitMask)==20,"Z mask ABI");
    DDPIXELFORMAT depth={0};depth.dwSize=sizeof(depth);depth.dwFlags=DDPF_ZBUFFER;depth.dwZBufferBitDepth=16;depth.dwZBitMask=0xffff;
    IDirect3DSurface9 *depth_surface=NULL;
    HRESULT depth_created=device?IDirect3DDevice9_CreateDepthStencilSurface(device,640,480,D3DFMT_D16,D3DMULTISAMPLE_NONE,0,TRUE,&depth_surface,NULL):E_FAIL;
    D3DSURFACE_DESC depth_desc={0};HRESULT depth_described=depth_surface?IDirect3DSurface9_GetDesc(depth_surface,&depth_desc):E_FAIL;
    if(depth_surface)IDirect3DSurface9_Release(depth_surface);
    for(unsigned i=0;i<sizeof(caps);i++)printf("%02x",((unsigned char*)&caps)[i]);
    printf("\",\"d16_format\":%lu,\"d16_match\":%lu,\"d16_created\":%lu,\"d16_described\":%lu,\"depth_dimensions\":[%lu,%lu],\"depth_format\":%u,\"d16_pixel_format_hex\":\"",(DWORD)depth_format,(DWORD)depth_match,(DWORD)depth_created,(DWORD)depth_described,depth_desc.Width,depth_desc.Height,(unsigned)depth_desc.Format);
    for(unsigned i=0;i<sizeof(depth);i++)printf("%02x",((unsigned char*)&depth)[i]);
    printf("\",\"target_get\":%lu,\"target_described\":%lu,\"target_descriptor_hex\":\"",(DWORD)target_get,(DWORD)target_described);
    for(unsigned i=0;i<sizeof(target_desc);i++)printf("%02x",((unsigned char*)&target_desc)[i]);
    printf("\",\"bound_depth_get\":%lu,\"bound_depth_described\":%lu,\"bound_depth_descriptor_hex\":\"",(DWORD)bound_get,(DWORD)bound_described);
    for(unsigned i=0;i<sizeof(bound_desc);i++)printf("%02x",((unsigned char*)&bound_desc)[i]);puts("\"}");
    if(device)IDirect3DDevice9_Release(device);IDirect3D9_Release(d3d);DestroyWindow(window);UnregisterClassW(klass.lpszClassName,klass.hInstance);FreeLibrary(module);return 0;
}
