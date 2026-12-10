/* Own silent PCM secondary buffer/stop-notification contract. No game assets. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <dsound.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>
typedef HRESULT(WINAPI *Create)(const GUID*,IDirectSound8**,IUnknown*);
static const GUID notify_iid={0xb0210783,0x89cd,0x11d0,{0xaf,8,0,0xa0,0xc9,0x25,0xcd,0x16}};
static int run_fixture(void){
 _Static_assert(offsetof(IDirectSoundBufferVtbl,Stop)/sizeof(void*)==18,"Stop slot");
 _Static_assert(offsetof(IDirectSoundBufferVtbl,Lock)/sizeof(void*)==11,"Lock slot");
 _Static_assert(offsetof(IDirectSoundBufferVtbl,Unlock)/sizeof(void*)==19,"Unlock slot");
 _Static_assert(offsetof(IDirectSoundBufferVtbl,Play)/sizeof(void*)==12,"Play slot");
 _Static_assert(offsetof(IDirectSoundNotifyVtbl,SetNotificationPositions)/sizeof(void*)==3,"notification slot");
 _Static_assert(sizeof(DSBUFFERDESC)==(sizeof(void*)==8?40:36),"buffer descriptor ABI");
 _Static_assert(sizeof(DSBPOSITIONNOTIFY)==(sizeof(void*)==8?16:8),"notification ABI");
 _Static_assert(offsetof(DSBPOSITIONNOTIFY,hEventNotify)==(sizeof(void*)==8?8:4),"event offset");
 HMODULE module=LoadLibraryExA("dsound.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!module)return 2;
 Create create=(Create)GetProcAddress(module,"DirectSoundCreate8");IDirectSound8 *root=NULL;
 if(!create||FAILED(create(NULL,&root,NULL)))return 3;
 HWND w=CreateWindowExA(0,"STATIC","RBO silent audio contract",WS_POPUP,0,0,64,64,NULL,NULL,GetModuleHandleW(NULL),NULL);if(!w)return 4;
 HRESULT coop=IDirectSound8_SetCooperativeLevel(root,w,DSSCL_PRIORITY);
 WAVEFORMATEX wave={0};wave.wFormatTag=WAVE_FORMAT_PCM;wave.nChannels=2;wave.nSamplesPerSec=44100;wave.wBitsPerSample=16;wave.nBlockAlign=4;wave.nAvgBytesPerSec=176400;
 DSBUFFERDESC desc={0};desc.dwSize=sizeof(desc);desc.dwFlags=0x101e8;desc.dwBufferBytes=58800;desc.lpwfxFormat=&wave;
 IDirectSoundBuffer *buffer=NULL;HRESULT created=IDirectSound8_CreateSoundBuffer(root,&desc,&buffer,NULL);if(FAILED(created)||!buffer)return 5;
 IDirectSoundNotify *notify=NULL;HRESULT queried=IDirectSoundBuffer_QueryInterface(buffer,&notify_iid,(void**)&notify);if(FAILED(queried)||!notify)return 6;
 HANDLE event=CreateEventW(NULL,FALSE,FALSE,NULL);if(!event)return 7;
 DSBPOSITIONNOTIFY position={DSBPN_OFFSETSTOP,event};HRESULT positioned=IDirectSoundNotify_SetNotificationPositions(notify,1,&position);
 void *a=NULL,*b=NULL;DWORD na=0,nb=0;
 HRESULT locked=IDirectSoundBuffer_Lock(buffer,0,0,&a,&na,&b,&nb,DSBLOCK_ENTIREBUFFER);
 if(SUCCEEDED(locked)){if(a)memset(a,0,na);if(b)memset(b,0,nb);}
 HRESULT unlocked=SUCCEEDED(locked)?IDirectSoundBuffer_Unlock(buffer,a,na,b,nb):E_FAIL;
 HRESULT volume=IDirectSoundBuffer_SetVolume(buffer,DSBVOLUME_MIN);
 HRESULT played=IDirectSoundBuffer_Play(buffer,0,0,DSBPLAY_LOOPING);Sleep(10);
 HRESULT stopped=IDirectSoundBuffer_Stop(buffer);DWORD waited=WaitForSingleObject(event,1000),status=~0u;
 HRESULT read=IDirectSoundBuffer_GetStatus(buffer,&status);
 ULONG notify_refs=IDirectSoundNotify_Release(notify),buffer_refs=IDirectSoundBuffer_Release(buffer),root_refs=IDirectSound8_Release(root);
 BOOL closed=CloseHandle(event);DestroyWindow(w);FreeLibrary(module);
 printf("{\"pointer_bytes\":%u,\"cooperation\":%lu,\"created\":%lu,\"query_notify\":%lu,\"positioned\":%lu,\"locked\":%lu,\"unlocked\":%lu,\"bytes\":%lu,\"volume\":%lu,\"played\":%lu,\"stopped\":%lu,\"waited\":%lu,\"status_read\":%lu,\"status\":%lu,\"notify_refs\":%lu,\"buffer_refs\":%lu,\"root_refs\":%lu,\"event_closed\":%s}\n",(unsigned)sizeof(void*),(DWORD)coop,(DWORD)created,(DWORD)queried,(DWORD)positioned,(DWORD)locked,(DWORD)unlocked,na+nb,(DWORD)volume,(DWORD)played,(DWORD)stopped,waited,(DWORD)read,status,notify_refs,buffer_refs,root_refs,closed?"true":"false");
 return 0;
}

/* Separate process-resource investigation, own SDK calls only. */
static void snapshot(unsigned index){
 DWORD handles=0;GetProcessHandleCount(GetCurrentProcess(),&handles);
 printf("{\"cycle\":%u,\"handles\":%lu,\"gdi\":%lu,\"user\":%lu}\n",index,handles,
 GetGuiResources(GetCurrentProcess(),GR_GDIOBJECTS),GetGuiResources(GetCurrentProcess(),GR_USEROBJECTS));
}
int main(int argc,char **argv){
 unsigned repetitions=argc>1?50:1;
 for(unsigned i=0;i<repetitions;i++){int r=run_fixture();if(r)return r;snapshot(i+1);}
 if(repetitions>1){Sleep(1000);snapshot(repetitions+1);}
 return 0;
}
