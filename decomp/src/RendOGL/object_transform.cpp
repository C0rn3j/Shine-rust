#include "ogl_view.h"
#include "ogl_scene_entry.h"

extern "C" {
extern OGLSceneRenderEntry* g_pCurrent_render_entity;
void __cdecl MultiplyMatrix4x4(float*, float*, float*);
}

struct OGLBasis48 {
    float origin[3];
    float basis[9];
};

static inline void TransformPoint(float* src, OGLObjectTransformState* mat, float* dst) {
    __asm {
        mov esi, src
        mov edx, mat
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

static inline void TransformDirection(float* src, OGLBasis48 mat, float* dst) {
    float* pm = mat.origin;
    __asm {
        mov esi, src
        mov edx, pm
        mov edi, dst
        fld dword ptr [esi]
        fld dword ptr [esi+4]
        fxch st(1)
        fld dword ptr [esi+8]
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

struct OGLObjectTransformRenderer {
    void SetObjectTransformAndLocalView(float* origin, float* basis);
};

void OGLObjectTransformRenderer::SetObjectTransformAndLocalView(float* origin, float* basis) {
    float m[16];
    g_OGLObjectTransformState.aOrigin[0] = origin[0];
    g_OGLObjectTransformState.aOrigin[1] = origin[1];
    g_OGLObjectTransformState.aOrigin[2] = origin[2];
    m[3] = 0.0f;
    m[7] = 0.0f;
    m[11] = 0.0f;
    m[15] = 1.0f;
    g_OGLObjectTransformState.aBasis[0] = basis[0];
    g_OGLObjectTransformState.aBasis[1] = basis[1];
    g_OGLObjectTransformState.aBasis[2] = basis[2];
    g_OGLObjectTransformState.aBasis[3] = basis[3];
    g_OGLObjectTransformState.aBasis[4] = basis[4];
    g_OGLObjectTransformState.aBasis[5] = basis[5];
    g_OGLObjectTransformState.aBasis[6] = basis[6];
    g_OGLObjectTransformState.aBasis[7] = basis[7];
    g_OGLObjectTransformState.aBasis[8] = basis[8];
    m[0] = g_OGLObjectTransformState.aBasis[0];
    m[1] = g_OGLObjectTransformState.aBasis[1];
    m[2] = g_OGLObjectTransformState.aBasis[2];
    m[4] = g_OGLObjectTransformState.aBasis[3];
    m[5] = g_OGLObjectTransformState.aBasis[4];
    m[6] = g_OGLObjectTransformState.aBasis[5];
    m[8] = g_OGLObjectTransformState.aBasis[6];
    m[9] = g_OGLObjectTransformState.aBasis[7];
    m[10] = g_OGLObjectTransformState.aBasis[8];
    m[12] = g_OGLObjectTransformState.aOrigin[0];
    m[13] = g_OGLObjectTransformState.aOrigin[1];
    m[14] = g_OGLObjectTransformState.aOrigin[2];
    MultiplyMatrix4x4(g_OGLViewState.world.aModelview_matrix, m, g_OGLObjectTransformState.aModelview_matrix);
    TransformPoint(g_OGLViewState.aOrigin, &g_OGLObjectTransformState, g_OGLObjectTransformState.aLocal_view_origin);
    TransformDirection(g_aGlobal_sun_dir, *(OGLBasis48*)&g_OGLObjectTransformState, g_OGLObjectTransformState.aLocal_sun_dir);
    float* dst = g_pCurrent_render_entity->aLocal_shadow_light_dir;
    float* src = g_pCurrent_render_entity->world_shadow_light_dir;
    TransformDirection(src, *(OGLBasis48*)&g_OGLObjectTransformState, dst);
}
