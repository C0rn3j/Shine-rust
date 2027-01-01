#include "ogl_bsp.h"
#include "ogl_shader_eval.h"
#include "ogl_timer.h"

struct OGLStatusHit {
    uchar unknown[40];
    char* name;
    OGLEffector* effector;
};

extern "C" {
extern ShineConsoleVariable* g_pCvar_scr_printrenderstatus;
extern ShineConsoleVariable* (__cdecl *g_pfnCvar_find)(const char*);
extern int *g_pScreen_cursor_x, *g_pScreen_cursor_y;
extern int g_nNvidia_var_fence_count;
extern int* g_pResource_reload_flag;
extern int DAT_200a5028;
extern float DAT_200a502c, DAT_204b8eb8;
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
void DrawPolygonDetailStatusOverlay();
void DrawCurveStatusOverlay();
void DrawModelStatusOverlay();
void DrawClientPolygonStatusOverlay();
void DrawBlendedPolygonStatusOverlay();
void DrawParticleStatusOverlay();
void DrawTriangleMeshStatusOverlay();
void DrawTerrainStatusOverlay();
}

#define STATUS_LINE(fmt, value) \
    *g_pScreen_cursor_x = 4; \
    sprintf(text, fmt, value); \
    DrawFormattedFontText((int)text, 3, -1, 1)

// 0x2004bd50
void OGLRendererBase::DrawRendererStatusOverlay(int*) {
    char text[1024];
    if (!g_pCvar_scr_printrenderstatus) {
        g_pCvar_scr_printrenderstatus = g_pfnCvar_find("scr_printrenderstatus");
        if (!g_pCvar_scr_printrenderstatus) return;
    }
    if (DAT_200a5028 <= 0) {
        uint lo, hi;
        SHINE_READ_COUNTER(lo, hi);
        float now = (float)((hi * 4294967296.0 + lo) * g_dblSeconds_per_cpu_cycle);
        if (DAT_200a502c != -1.0f && now != DAT_200a502c)
            DAT_204b8eb8 = (now - DAT_200a502c) * 0.1f;
        DAT_200a502c = now;
        DAT_200a5028 = 10;
    }
    --DAT_200a5028;
    if (!DAT_204b8eb8) return;
    SelectRendererFontIndex(0);
    sprintf(text, "Game fps: %f\n", 1.0f / DAT_204b8eb8);
    *g_pScreen_cursor_y = video_height - 8;
    *g_pScreen_cursor_x = 4;
    DrawFormattedFontText((int)text, 3, -1, 1);
    SelectRendererFontIndex(0);
    switch (g_pCvar_scr_printrenderstatus->integer_value) {
    case 2: DrawPolygonDetailStatusOverlay(); break;
    case 3: DrawCurveStatusOverlay(); break;
    case 4: DrawModelStatusOverlay(); break;
    case 5: DrawClientPolygonStatusOverlay(); break;
    case 6: DrawBlendedPolygonStatusOverlay(); break;
    case 7: DrawParticleStatusOverlay(); break;
    case 8: DrawTriangleMeshStatusOverlay(); break;
    case 9: DrawTerrainStatusOverlay(); break;
    case 10: DrawTextureAndEffectorUsageOverlay(); break;
    default:
        STATUS_LINE("Render Elements: %i\n", batch_counters.elements);
        STATUS_LINE("Render Effectors: %i\n", batch_counters.batches);
        STATUS_LINE("Render vertexes: %i\n", batch_counters.vertices);
        STATUS_LINE("Render triangles: %i\n", batch_counters.layer_indices / 3);
        STATUS_LINE("Render triangles by pass: %i\n", batch_counters.indices / 3);
        if (g_nNvidia_var_fence_count) {
            STATUS_LINE("Num non finished fences: %i\n", batch_counters.unfinished_fences);
            STATUS_LINE("Num fences: %i\n", batch_counters.fences);
        }
        if (g_cvar_r_MeasureOverdraw.integer_value) {
            STATUS_LINE("Overdraw: %.2f\n", batch_counters.overdraw / (video_width * video_height));
        }
        *g_pScreen_cursor_x = 4;
        DrawFormattedFontText((int)"\nGeneral status info:\n", 3, -1, 1);
    }
    // The factory slot is read as a pointer to the current hit here.
    if (*g_pResource_reload_flag && ((OGLStatusHit*)*g_pResource_reload_flag)->effector) {
        *g_pScreen_cursor_x = 4;
        OGLStatusHit* hit = (OGLStatusHit*)*g_pResource_reload_flag;
        if (hit->effector->material)
            sprintf(text, "Hit Effector: %s,     Material: %s\n\n", hit->name,
                    ((OGLEngineMaterial*)hit->effector->material)->name);
        else
            sprintf(text, "Hit Effector: %s,     Material: NULL\n\n", hit->name);
        DrawFormattedFontText((int)text, 3, -1, 1);
    }
    OGLBspLeaf* leaf = g_pBsp_world->FindBspLeafContainingPoint(g_OGLRenderFrameInput.origin);
    STATUS_LINE("Leaf Occlude: %d\n", leaf - g_pBsp_world->leaves.data);
}
