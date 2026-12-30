#include "ogl_terrain.h"
#include "ogl_cvars.h"
#include "ogl_scene_entry.h"
#include "ogl_render_key.h"

extern "C" {
extern int g_nTerrain_cull_counts[3];
int __cdecl ClassifyTransformedBoundsAgainstFrustum(float*);
void __cdecl FreeProcedurePixelsIfNonNull(void*);
void __cdecl RendererFreeIfNonNull(void*);
}

OGLTerrain::OGLTerrain() {
    kind = 16;
    active |= 5;
    flHeight_scale = 0.6666667f;
    flLod_bias = 0.0055555557f;
    flView_distance = 512.0f;
    flFog_distance = 256.0f;
    flDetail_scale = 46.66f;
    flDetail_texcoord_scale = 0.25f;
    flScale_y = 1.0f;
    flScale_x = 1.0f;
}

OGLTerrain::~OGLTerrain() {
    if (pHeight_map) { FreeProcedurePixelsIfNonNull(pHeight_map); pHeight_map = 0; }
    if (pSector_mask) { FreeProcedurePixelsIfNonNull(pSector_mask); pSector_mask = 0; }
    if (pSmoothed_heightmap) { FreeProcedurePixelsIfNonNull(pSmoothed_heightmap); pSmoothed_heightmap = 0; }
    visible_sectors.Free();
    for (int i = 0; i < sectors.count; ++i) {
        if (sectors[i]) delete sectors[i];
    }
    sectors.Free();
    spatial_nodes.Free();
}

void OGLTerrain::InvokeSlot8WithZeroFlag(void* pArg) {
    Slot08((uint)pArg, 0);
}

void OGLTerrain::InvokeSlot8WithOffset2cAnd8(void* context) {
    uint* ctx = (uint*)context;
    Slot08(ctx[11], ctx[2]);
}

int OGLTerrain::Slot08(uint entity_u, uint mode_u) {
    if (!g_cvar_r_Terrains.integer_value) return 1;
    OGLSceneRenderEntry* entity = (OGLSceneRenderEntry*)entity_u;
    float bounds[6];
    bounds[0] = aBounds_min[0] + entity->origin[0];
    bounds[1] = aBounds_min[1] + entity->origin[1];
    bounds[2] = aBounds_min[2] + entity->origin[2];
    bounds[3] = aBounds_max[0] + entity->origin[0];
    bounds[4] = aBounds_max[1] + entity->origin[1];
    bounds[5] = aBounds_max[2] + entity->origin[2];
    int res = ClassifyTransformedBoundsAgainstFrustum(bounds);
    if (res == 2) {
        ++g_nTerrain_cull_counts[0];
        return 1;
    }
    if (res == 0) ++g_nTerrain_cull_counts[1];
    else ++g_nTerrain_cull_counts[2];
    int idx = g_OGLRenderFrameInput.scene_entity_count;
    g_OGLRenderFrameInput.scene_entities[g_OGLRenderFrameInput.scene_entity_count++] = entity;
    uint q = g_render_key_queue_count++ & 0xffff;
    g_aRender_key_queue[q].key = (idx << 18) | ((uint*)mode_u)[1];
    g_aRender_key_queue[q].element = (uint)this;
    return 1;
}
