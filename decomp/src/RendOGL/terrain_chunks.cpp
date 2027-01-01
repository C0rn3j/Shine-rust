#include "ogl_terrain.h"
#include "ogl_view.h"
#include "ogl_calls.h"
#include "ogl_bind.h"
#include "ogl_cvars.h"

extern "C" {
extern int DAT_20214670;
extern float g_flRender_scene_time;
extern uchar g_bHasExtGL_EXT_texture_lod_bias;
}

struct OGLTerrainSectorDraw : OGLTerrainSector {
    void DrawTerrainChunkLodWithStitchedEdges();
    void DrawTerrainChunkLodHeightAlphaStitched();
};

static __forceinline void SelectTextureUnitInline(OGLRenderer* r, int unit) {
    if (g_pfnActive_LogGlActiveTextureARB && r->active_texture_unit != unit) {
        r->active_texture_unit = unit;
        glActiveTextureARB(0x84c0 + unit);
        glClientActiveTextureARB(0x84c0 + unit);
    }
}

void OGLTerrain::RenderVisibleTerrainChunks() {
    OGLRenderer* renderer = g_pActive_renderer;
    *(float*)&unknown_1070[0] = g_OGLViewState.aOrigin[0] - (float)*(int*)&flHalf_width;
    *(float*)&unknown_1070[1] = g_OGLViewState.aOrigin[1] - (float)*(int*)&flHalf_width;
    *(uchar*)&unknown_1088[0] = 0;

    glTexEnvi(0x2300, 0x2200, 0x2101);
    g_pActive_renderer->SetCullModeCached(1);
    if (g_cvar_r_ShowLines.integer_value) renderer->OpenGLApplyPackedRenderState(0x11000);
    else renderer->OpenGLApplyPackedRenderState(0x165);

    DAT_20214670 += visible_sectors.count;
    for (int i = 0; i < visible_sectors.count; ++i) {
        OGLTerrainSectorDraw* sector = (OGLTerrainSectorDraw*)visible_sectors.data[i];
        glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
        if (sector->distance >= flView_distance_minus_64) {
            BindTexture2DImpl(renderer, sector->texture_tile);
            sector->DrawTerrainChunkLodHeightAlphaStitched();
        } else if (!*(uchar*)&unknown_1088[0] || sector->distance >= flScale_x * 80.0f) {
            BindTexture2DImpl(renderer, sector->texture_tile);
            sector->DrawTerrainChunkLodWithStitchedEdges();
        } else {
            if (renderer->feature_flags & 1) {
                renderer->SelectOpenGLTextureUnitCached(1);
                glEnable(0xde1);
            }
            SelectTextureUnitInline(renderer, 0);
            BindTexture2DImpl(renderer, sector->texture_tile);
            sector->DrawTerrainChunkLodWithStitchedEdges();
            if (renderer->feature_flags & 1) {
                renderer->SelectOpenGLTextureUnitCached(1);
                glDisable(0xde1);
                glDisableClientState(0x8078);
                renderer->SelectOpenGLTextureUnitCached(0);
            }
        }
        *(float*)&sector->frame_stamp = g_flRender_scene_time;
    }

    if (g_bHasExtGL_EXT_texture_lod_bias) {
        SelectTextureUnitInline(renderer, 1);
        glTexEnvf(0x8500, 0x8501, 0.0f);
        SelectTextureUnitInline(renderer, 0);
    }
    glTexEnvi(0x2300, 0x2200, 0x2100);
}
