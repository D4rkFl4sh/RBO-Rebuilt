/* Own manual-test entry point. Launches the isolated PowerShell test wrapper;
   does not load or execute the original game. Visual acceptance belongs to user. */
#define UNICODE
#define _UNICODE
#include <windows.h>
#include <stdio.h>
#include <wchar.h>
int main(void) {
 wchar_t system[MAX_PATH],program[MAX_PATH*2];
 wchar_t command[]=L"powershell.exe -NoProfile -ExecutionPolicy Bypass -File \"C:\\Decompiler\\Projects\\RBO-Native\\scripts\\start_visual_test.ps1\" -BuildDirectory \"C:\\Decompiler\\Projects\\RBO-Native\\out\\f4-startup\\intro-frame-20261124-024\" -DataRoot \"C:\\Decompiler\\Projects\\RBOOG\\Ragnarok Battle Offline OG\" -PreviewSize 1024x768";
 DWORD n=GetSystemDirectoryW(system,MAX_PATH);if(!n||n>=MAX_PATH)return 1;
 swprintf(program,MAX_PATH*2,L"%ls\\WindowsPowerShell\\v1.0\\powershell.exe",system);
 STARTUPINFOW startup={0};PROCESS_INFORMATION process={0};startup.cb=sizeof(startup);
 puts("RBO Native - Prueba visual manual F4\nVisor 1024x768. Solo advertencia inicial; aun sin titulo ni juego.\nAl quedar lista la imagen, Esc o X cierra el visor.");
 if(!CreateProcessW(program,command,NULL,NULL,FALSE,0,NULL,L"C:\\Decompiler\\Projects\\RBO-Native",&startup,&process)) {printf("No se pudo iniciar la prueba: %lu\n",GetLastError());getchar();return 1;}
 CloseHandle(process.hThread);WaitForSingleObject(process.hProcess,INFINITE);DWORD code=1;GetExitCodeProcess(process.hProcess,&code);CloseHandle(process.hProcess);
 printf("\nPrueba finalizada. Codigo: %lu.\nConserva la carpeta de resultados indicada arriba.\nPresiona Enter para cerrar.\n",code);getchar();return (int)code;
}
