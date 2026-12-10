/* SDK/header layout oracle: own code compiled for each pointer width. */
#define CINTERFACE
#define COBJMACROS
#include <windows.h>
#include <ddraw.h>
#include <stddef.h>
#include <stdio.h>
int main(void){
    printf("{\"pointer_bytes\":%u,\"descriptor_size\":%u,\"surface_offset\":%u,\"pixel_format_offset\":%u,\"caps_offset\":%u,\"texture_stage_offset\":%u,\"get_display_mode_slot\":%u,\"release_slot\":%u}\n",
        (unsigned)sizeof(void*),(unsigned)sizeof(DDSURFACEDESC2),
        (unsigned)offsetof(DDSURFACEDESC2,lpSurface),(unsigned)offsetof(DDSURFACEDESC2,ddpfPixelFormat),
        (unsigned)offsetof(DDSURFACEDESC2,ddsCaps),(unsigned)offsetof(DDSURFACEDESC2,dwTextureStage),
        (unsigned)(offsetof(IDirectDraw7Vtbl,GetDisplayMode)/sizeof(void*)),
        (unsigned)(offsetof(IDirectDraw7Vtbl,Release)/sizeof(void*)));
    return 0;
}
