/* Own independent Win32 reference: data-only resource DLL, never original EXE. */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

static int dump(HDC dc,HBITMAP bitmap,int width,int height,const char *path){
    BITMAPINFO info={0};
    info.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);info.bmiHeader.biWidth=width;
    info.bmiHeader.biHeight=-height;info.bmiHeader.biPlanes=1;
    info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
    size_t size=(size_t)width*height*4;unsigned char *pixels=calloc(1,size);
    if(!pixels)return 0;
    int ok=GetDIBits(dc,bitmap,0,height,pixels,&info,DIB_RGB_COLORS)==height;
    FILE *out=ok?fopen(path,"wb"):NULL;
    if(!out)ok=0;
    if(out){ok=fwrite(pixels,1,size,out)==size;fclose(out);}
    free(pixels);return ok;
}
int main(int argc,char **argv){
    if(argc!=4)return 2;
    HMODULE module=LoadLibraryExA(argv[1],NULL,LOAD_LIBRARY_AS_DATAFILE|LOAD_LIBRARY_AS_IMAGE_RESOURCE);
    if(!module)return 3;
    HICON icon=LoadIconA(module,MAKEINTRESOURCEA(101));ICONINFO info={0};BITMAP bitmap={0};
    int ok=icon&&GetIconInfo(icon,&info)&&info.hbmColor&&GetObjectA(info.hbmColor,sizeof(bitmap),&bitmap);
    HDC dc=CreateCompatibleDC(NULL);
    if(ok&&dc){ok=dump(dc,info.hbmColor,bitmap.bmWidth,bitmap.bmHeight,argv[2])&&dump(dc,info.hbmMask,bitmap.bmWidth,bitmap.bmHeight,argv[3]);}
    else ok=0;
    if(dc)DeleteDC(dc);
    if(info.hbmColor)DeleteObject(info.hbmColor);
    if(info.hbmMask)DeleteObject(info.hbmMask);
    /* LoadIcon's shared handle is owned by Windows/module, not this probe. */
    FreeLibrary(module);
    if(ok)printf("%ld %ld\n",bitmap.bmWidth,bitmap.bmHeight);
    return ok?0:4;
}
