#include "ogl_scene_entry.h"

extern "C" void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)

// 0x20013530: only the twelve floats and three fields below are reset.
inline OGLSceneRenderEntry::OGLSceneRenderEntry() {
    memset(origin, 0, sizeof(origin) + sizeof(aRender_axis));
    render_flags = 0;
    light_flare = 0;
    effector = 0;
}

struct OGLRenderBatch {
    uchar storage[32];
    OGLRenderBatch() {}
    ~OGLRenderBatch() {}
};

extern "C" {
OGLSceneRenderEntry g_aSmd_bone_render_entries[512];
OGLRenderBatch g_aRenderBatches[1024];
}
