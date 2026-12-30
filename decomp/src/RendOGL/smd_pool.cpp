#include "ogl_types.h"

extern "C" void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)

// 0x20013530: only the twelve floats and three fields below are reset.
struct OGLSceneRenderEntry {
    uchar before_origin[0x160];
    float origin_and_axes[12];
    uchar before_flags[0x350 - 0x190];
    uint render_flags;
    void* effector;
    void* light_flare;
    uchar tail[0x46c - 0x35c];

    OGLSceneRenderEntry() {
        memset(origin_and_axes, 0, sizeof(origin_and_axes));
        render_flags = 0;
        light_flare = 0;
        effector = 0;
    }
};

struct OGLRenderBatch {
    uchar storage[32];
    OGLRenderBatch() {}
    ~OGLRenderBatch() {}
};

extern "C" {
OGLSceneRenderEntry g_aSmd_bone_render_entries[512];
OGLRenderBatch g_aRenderBatches[1024];
}
