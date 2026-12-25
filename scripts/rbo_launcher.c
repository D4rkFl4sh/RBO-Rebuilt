/* Stable own launcher. Runtime builds are selected by a local manifest. */
#ifndef UNICODE
#define UNICODE
#endif
#ifndef _UNICODE
#define _UNICODE
#endif
#include <windows.h>
#include <wchar.h>
#ifndef RBO_UI_SCRIPT
#define RBO_UI_SCRIPT L"rbo_launcher.ps1"
#endif
int WINAPI wWinMain(HINSTANCE instance,HINSTANCE prior,LPWSTR args,int show) {
 (void)instance;(void)prior;(void)args;(void)show;
 wchar_t root[32768],system[MAX_PATH],program[MAX_PATH*2],command[32768];
 DWORD n=GetModuleFileNameW(NULL,root,32768);
 if(!n||n>=32768)return 1;
 wchar_t *last=wcsrchr(root,L'\\');if(!last)return 1;*last=0;
 n=GetSystemDirectoryW(system,MAX_PATH);if(!n||n>=MAX_PATH)return 1;
 swprintf(program,MAX_PATH*2,L"%ls\\WindowsPowerShell\\v1.0\\powershell.exe",system);
 swprintf(command,32768,L"powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File \"%ls\\scripts\\%ls\"",root,RBO_UI_SCRIPT);
 /* No console, but do not hide the user's first GUI window through STARTUPINFO. */
 STARTUPINFOW s={0};PROCESS_INFORMATION p={0};s.cb=sizeof(s);
 if(!CreateProcessW(program,command,NULL,NULL,FALSE,CREATE_NO_WINDOW,NULL,root,&s,&p)){
  MessageBoxW(NULL,L"No se pudo iniciar el launcher.",L"RBO-Rebuilt",MB_OK|MB_ICONERROR);return 1;
 }
 CloseHandle(p.hThread);CloseHandle(p.hProcess);return 0;
}
