/* Own native x86/x64 keyboard ABI/API oracle. Local bounded diagnostic only. */
#define CINTERFACE
#define COBJMACROS
#define DIRECTINPUT_VERSION 0x0800
#include <windows.h>
#include <dinput.h>
#include <ole2.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>
typedef HRESULT (WINAPI *Create)(HINSTANCE,DWORD,REFIID,void**,IUnknown*);
static const GUID input8={0xbf798030,0x483a,0x4da2,{0xaa,0x99,0x5d,0x64,0xed,0x36,0x97,0}};
static const GUID keyboard={0x6f1d2b61,0xd5a0,0x11cf,{0xbf,0xc7,0x44,0x45,0x53,0x54,0,0}};
/* Own SDK serialization: addresses never appear in the observation. */
static void print_format(const DIDATAFORMAT *format){
    printf("{\"flags\":%lu,\"data_size\":%lu,\"objects\":[",format->dwFlags,format->dwDataSize);
    for(DWORD i=0;i<format->dwNumObjs;i++){
        const DIOBJECTDATAFORMAT *o=&format->rgodf[i];
        if(i)printf(",");printf("{\"guid\":");
        if(o->pguid){const unsigned char *b=(const unsigned char*)o->pguid;printf("[");for(int j=0;j<16;j++){if(j)printf(",");printf("%u",b[j]);}printf("]");}else printf("null");
        printf(",\"offset\":%lu,\"kind\":%lu,\"flags\":%lu}",o->dwOfs,o->dwType,o->dwFlags);
    }
    printf("]}");
}
int main(int argc,char **argv){
    HRESULT init=CoInitialize(NULL);if(FAILED(init))return 2;
    HMODULE module=LoadLibraryExA("dinput8.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!module){CoUninitialize();return 3;}
    Create create=(Create)GetProcAddress(module,"DirectInput8Create");IDirectInput8A *object=NULL;
    HRESULT hr=create?create(GetModuleHandleA(NULL),0x800,&input8,(void**)&object,NULL):E_FAIL;
    IDirectInputDevice8A *device=NULL;HRESULT device_hr=0;ULONG device_count=0;
    int mouse_mode=argc>1&&!strcmp(argv[1],"--mouse");
    int state_mode=mouse_mode||(argc>1&&!strcmp(argv[1],"--state"));
    IDirectInputDevice8A *mouse_device=NULL;HRESULT mouse_hr=0,mouse_format_hr=0;ULONG mouse_count=0;
    int acquire_mode=state_mode||(argc>1&&!strcmp(argv[1],"--acquire"));
    HRESULT poll_hr=0,state_hr=0,reacquire_hr=0;DWORD state_words[64]={0};
    int buffer_mode=acquire_mode||(argc>1&&!strcmp(argv[1],"--buffer"));
    HRESULT acquire_hr=0,unacquire_hr=0;int foreground=0;
    int cooperation_mode=buffer_mode||(argc>1&&!strcmp(argv[1],"--cooperation"));
    HRESULT buffer_hr=0,read_buffer_hr=0;DWORD buffer_count=0;
    int format_mode=cooperation_mode||(argc>1&&!strcmp(argv[1],"--format"));
    HWND window=cooperation_mode?CreateWindowExA(0,"STATIC","RBO own ABI oracle",WS_POPUP,0,0,32,32,NULL,NULL,GetModuleHandleA(NULL),NULL):NULL;
    if(cooperation_mode&&!window){if(object)object->lpVtbl->Release(object);FreeLibrary(module);CoUninitialize();return 5;}
    HRESULT cooperation_hr=0;
    int keyboard_mode=format_mode||(argc>1&&!strcmp(argv[1],"--keyboard"));
    HRESULT format_hr=0;
    if(keyboard_mode&&object){device_hr=object->lpVtbl->CreateDevice(object,&keyboard,&device,NULL);if(device){if(format_mode)format_hr=device->lpVtbl->SetDataFormat(device,&c_dfDIKeyboard);if(cooperation_mode)cooperation_hr=device->lpVtbl->SetCooperativeLevel(device,window,DISCL_NONEXCLUSIVE|DISCL_FOREGROUND);if(buffer_mode){DIPROPDWORD property={{sizeof(DIPROPDWORD),sizeof(DIPROPHEADER),0,DIPH_DEVICE},100};
        buffer_hr=device->lpVtbl->SetProperty(device,DIPROP_BUFFERSIZE,&property.diph);
        property.dwData=0;read_buffer_hr=device->lpVtbl->GetProperty(device,DIPROP_BUFFERSIZE,&property.diph);buffer_count=property.dwData;}
        if(acquire_mode){ShowWindow(window,SW_SHOW);SetForegroundWindow(window);foreground=GetForegroundWindow()==window;
            acquire_hr=device->lpVtbl->Acquire(device);
            if(state_mode){poll_hr=device->lpVtbl->Poll(device);state_hr=device->lpVtbl->GetDeviceState(device,sizeof(state_words),state_words);
                if(FAILED(state_hr))reacquire_hr=device->lpVtbl->Acquire(device);}
            unacquire_hr=device->lpVtbl->Unacquire(device);}
        if(mouse_mode){const GUID mouse={0x6f1d2b60,0xd5a0,0x11cf,{0xbf,0xc7,0x44,0x45,0x53,0x54,0,0}};
            mouse_hr=object->lpVtbl->CreateDevice(object,&mouse,&mouse_device,NULL);
            if(mouse_device)mouse_format_hr=mouse_device->lpVtbl->SetDataFormat(mouse_device,&c_dfDIMouse2);}
        device_count=device->lpVtbl->Release(device);
        if(mouse_device)mouse_count=mouse_device->lpVtbl->Release(mouse_device);}}
    ULONG count=object?object->lpVtbl->Release(object):0;
    if(window)DestroyWindow(window);
    FreeLibrary(module);CoUninitialize();
    if(hr!=DI_OK){fprintf(stderr,"DirectInput8Create: %08lx\n",(DWORD)hr);return 4;}
    printf("{\"poll_result\":%lu,\"state_result\":%lu,\"reacquire_result\":%lu,\"state\":[",(DWORD)poll_hr,(DWORD)state_hr,(DWORD)reacquire_hr);
    if(state_mode){const BYTE *b=(const BYTE*)state_words;for(int i=0;i<256;i++){if(i)printf(",");printf("%u",b[i]);}}printf("],");
    printf("\"acquire_result\":%lu,\"unacquire_result\":%lu,\"foreground\":%s,",(DWORD)acquire_hr,(DWORD)unacquire_hr,foreground?"true":"false");
    printf("\"buffer_result\":%lu,\"read_buffer_result\":%lu,\"buffer_count\":%lu,\"property_bytes\":%u,",(DWORD)buffer_hr,(DWORD)read_buffer_hr,buffer_count,(unsigned)sizeof(DIPROPDWORD));
    printf("\"cooperation_result\":%lu,\"cooperation_flags\":6,\"format_result\":%lu,\"format\":",(DWORD)cooperation_hr,(DWORD)format_hr);
    if(format_mode)print_format(&c_dfDIKeyboard);else printf("null");
    printf(",\"mouse_created\":%lu,\"mouse_format_result\":%lu,\"mouse_released_count\":%lu,\"mouse_format\":",(DWORD)mouse_hr,(DWORD)mouse_format_hr,(DWORD)mouse_count);
    if(mouse_mode)print_format(&c_dfDIMouse2);else printf("null");
    printf(",\"device_created\":%lu,\"device_released_count\":%lu,",(DWORD)device_hr,(DWORD)device_count);
    printf("\"pointer_bytes\":%u,\"created\":%lu,\"released_count\":%lu,\"release_slot\":%u,\"create_device_slot\":%u,\"data_format_size\":%u,\"object_format_size\":%u,\"format_objects_offset\":%u,\"object_offset_field\":%u,\"device_instance_size\":%u,\"device_data_size\":%u}\n",
        (unsigned)sizeof(void*),(DWORD)hr,(DWORD)count,
        (unsigned)(offsetof(IDirectInput8AVtbl,Release)/sizeof(void*)),(unsigned)(offsetof(IDirectInput8AVtbl,CreateDevice)/sizeof(void*)),
        (unsigned)sizeof(DIDATAFORMAT),(unsigned)sizeof(DIOBJECTDATAFORMAT),(unsigned)offsetof(DIDATAFORMAT,rgodf),
        (unsigned)offsetof(DIOBJECTDATAFORMAT,dwOfs),(unsigned)sizeof(DIDEVICEINSTANCEA),(unsigned)sizeof(DIDEVICEOBJECTDATA));
    return 0;
}
