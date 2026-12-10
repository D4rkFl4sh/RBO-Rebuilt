/* Own silent mono PCM effect buffer/flags contract. No game samples. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <dsound.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
typedef HRESULT(WINAPI *Create)(const GUID*,IDirectSound8**,IUnknown*);
int main(int argc,char **argv){
 HMODULE m=LoadLibraryExA("dsound.dll",NULL,LOAD_LIBRARY_SEARCH_SYSTEM32);if(!m)return 2;
 Create create=(Create)GetProcAddress(m,"DirectSoundCreate8");IDirectSound8 *root=NULL;if(!create||FAILED(create(NULL,&root,NULL)))return 3;
 HWND w=CreateWindowExW(0,L"STATIC",L"RBO own effect PCM fixture",WS_POPUP,0,0,32,32,NULL,NULL,NULL,NULL);if(!w)return 4;
 HRESULT coop=IDirectSound8_SetCooperativeLevel(root,w,DSSCL_NORMAL);
 WAVEFORMATEX wave={0};wave.wFormatTag=1;wave.nChannels=1;wave.nSamplesPerSec=22050;wave.wBitsPerSample=16;wave.nBlockAlign=2;wave.nAvgBytesPerSec=44100;
 wave.cbSize=argc>1?(WORD)strtoul(argv[1],NULL,0):0;
 DSBUFFERDESC desc={0};desc.dwSize=sizeof(desc);desc.dwFlags=0x180e0;desc.dwBufferBytes=44100;desc.lpwfxFormat=&wave;
 IDirectSoundBuffer *b=NULL;HRESULT made=IDirectSound8_CreateSoundBuffer(root,&desc,&b,NULL);if(FAILED(made)||!b)return 5;
 DSBCAPS caps={0};caps.dwSize=sizeof(caps);HRESULT described=IDirectSoundBuffer_GetCaps(b,&caps);
 void *a=NULL,*c=NULL;DWORD na=0,nc=0;HRESULT locked=IDirectSoundBuffer_Lock(b,0,0,&a,&na,&c,&nc,DSBLOCK_ENTIREBUFFER);
 if(SUCCEEDED(locked)){if(a)memset(a,0,na);if(c)memset(c,0,nc);}
 HRESULT unlocked=SUCCEEDED(locked)?IDirectSoundBuffer_Unlock(b,a,na,c,nc):E_FAIL;
 HRESULT volume=IDirectSoundBuffer_SetVolume(b,DSBVOLUME_MIN),pan=IDirectSoundBuffer_SetPan(b,0),freq=IDirectSoundBuffer_SetFrequency(b,22050),position=IDirectSoundBuffer_SetCurrentPosition(b,0);
 HRESULT play=IDirectSoundBuffer_Play(b,0,0,0),stop=IDirectSoundBuffer_Stop(b);DWORD status=~0u;HRESULT get=IDirectSoundBuffer_GetStatus(b,&status);
 ULONG br=IDirectSoundBuffer_Release(b),rr=IDirectSound8_Release(root);DestroyWindow(w);FreeLibrary(m);
 printf("{\"pointer_bytes\":%u,\"cooperation\":%lu,\"created\":%lu,\"described\":%lu,\"caps\":%lu,\"bytes\":%lu,\"locked\":%lu,\"unlocked\":%lu,\"volume\":%lu,\"pan\":%lu,\"frequency\":%lu,\"position\":%lu,\"play\":%lu,\"stop\":%lu,\"status_result\":%lu,\"status\":%lu,\"releases\":[%lu,%lu]}\n",(unsigned)sizeof(void*),(DWORD)coop,(DWORD)made,(DWORD)described,caps.dwFlags,caps.dwBufferBytes,(DWORD)locked,(DWORD)unlocked,(DWORD)volume,(DWORD)pan,(DWORD)freq,(DWORD)position,(DWORD)play,(DWORD)stop,(DWORD)get,status,br,rr);return 0;
}
