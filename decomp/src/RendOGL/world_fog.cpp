#include "ogl_lightmap.h"
#include "ogl_calls.h"
#include "ogl_cvars.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
int g_glFogMode = 0x2601;
double g_glFogDensity;
}

void OGLRenderer::ApplyRendererFogState() {
    if (g_cvar_gl_NoHWfog.integer_value || !fog_mode) {
        glDisable(0xb60);
        return;
    }
    float color[4], start, end;
    color[0] = fog_color[0];
    color[1] = fog_color[1];
    color[2] = fog_color[2];
    color[3] = 1;
    g_glFogDensity = fog_density_or_distance;
    switch (fog_mode) {
    case 1: {
        g_glFogMode = 0x2601;
        start = 1;
        double distance = (g_glFogDensity * 10000.0);
        end = (float)distance;
        break;
    }
    case 2:
        g_glFogMode = 0x800;
        g_glFogDensity *= 0.0001;
        break;
    case 3:
        g_glFogMode = 0x801;
        g_glFogDensity *= 0.0001;
        break;
    }
    glEnable(0xb60);
    glFogi(0xb65, g_glFogMode);
    glHint(0xc54, 0x1102);
    // The original only assigns these two arguments for linear fog.
    glFogf(0xb63, start);
    glFogf(0xb64, end);
    glFogf(0xb62, (float)g_glFogDensity);
    glFogfv(0xb66, color);
}

void OGLRenderer::ConfigureWorldFogAndResetLightmaps(OGLWorldFogConfig* fog) {
    sentinel_430c = -1;
    sentinel_4314 = -1;
    fog_density_or_distance = fog->density_or_distance;
    fog_color[0] = fog->color[0];
    fog_color[1] = fog->color[1];
    fog_color[2] = fog->color[2];
    if (!_stricmp(fog->mode_name, "None")) fog_mode = 0;
    else if (!_stricmp(fog->mode_name, "Linear")) fog_mode = 1;
    else if (!_stricmp(fog->mode_name, "Exp")) fog_mode = 2;
    else if (!_stricmp(fog->mode_name, "Exp2")) fog_mode = 3;
    else fog_mode = 0;
    memset(g_aDirty_lightmap_surface_heads, 0, sizeof(g_aDirty_lightmap_surface_heads));
}
