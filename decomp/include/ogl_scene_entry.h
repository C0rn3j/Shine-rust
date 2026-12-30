#ifndef SHINE_DECOMP_OGL_SCENE_ENTRY_H
#define SHINE_DECOMP_OGL_SCENE_ENTRY_H

#include "ogl_types.h"

union OGLPackedColor {
    uint u32;
    uchar b[4];
};
typedef char OGLPackedColor_size_check[sizeof(OGLPackedColor) == 4 ? 1 : -1];

struct OGLEffector;
struct OGLLightFlareInstance;
struct OGLSceneRenderEntry {
    uchar pad_00[0x20];
    uint entity_flags;
    OGLPackedColor rgba;
    uchar pad_28[0xc];
    int entity_kind;
    uchar pad_38[0x128];
    float origin[3], aRender_axis[9];
    uchar pad_190[0x1c0];
    uint render_flags;
    OGLEffector* effector;
    OGLLightFlareInstance* light_flare;
    float flStart_time;
    uchar pad_360[0x5c];
    int particle_emit_count;
    uchar pad_3c0[0x20];
    float world_shadow_light_dir[3], aLocal_shadow_light_dir[3];
    int last_render_frame;
    void* source_entity;
    int base_entry_index, bone_index, unknown_408;
    float inverse_matrix[12], render_matrix[12];

    OGLSceneRenderEntry();
};
typedef char OGLSceneRenderEntry_size_check[sizeof(OGLSceneRenderEntry) == 0x46c ? 1 : -1];

#endif
