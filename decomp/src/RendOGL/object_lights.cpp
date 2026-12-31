#include "ogl_view.h"
#include "ogl_lightmap.h"

// 0x20047be0: TransformDynamicLightsToObjectSpace
extern "C" void __cdecl TransformDynamicLightsToObjectSpace() {
    int i;
    for (i = 0; i < g_OGLRenderFrameInput.light_count; ++i) {
        OGLDynamicLight* light = &g_OGLRenderFrameInput.lights[i];
        float* dst = light->local_position;
        float* src = light->world_position;
        __asm {
            mov esi, src
            mov edx, offset g_OGLObjectTransformState
            mov edi, dst
            fld dword ptr [esi]
            fld dword ptr [esi+4]
            fld dword ptr [esi+8]
            fxch st(2)
            fsub dword ptr [edx]
            fxch st(1)
            fsub dword ptr [edx+4]
            fxch st(2)
            fsub dword ptr [edx+8]
            fxch st(1)
            fld st(0)
            fmul dword ptr [edx+0x0c]
            fld st(1)
            fmul dword ptr [edx+0x18]
            fxch st(2)
            fmul dword ptr [edx+0x24]
            fxch st(4)
            fld st(0)
            fmul dword ptr [edx+0x10]
            fld st(1)
            fmul dword ptr [edx+0x1c]
            fxch st(2)
            fmul dword ptr [edx+0x28]
            fxch st(1)
            faddp st(3), st(0)
            faddp st(5), st(0)
            faddp st(2), st(0)
            fxch st(2)
            fld st(0)
            fmul dword ptr [edx+0x14]
            fld st(1)
            fmul dword ptr [edx+0x20]
            fxch st(2)
            fmul dword ptr [edx+0x2c]
            fxch st(1)
            faddp st(4), st(0)
            faddp st(4), st(0)
            faddp st(1), st(0)
            fstp dword ptr [edi+4]
            fstp dword ptr [edi]
            fstp dword ptr [edi+8]
        }
    }
    g_nActive_dlight_count = i;
}
