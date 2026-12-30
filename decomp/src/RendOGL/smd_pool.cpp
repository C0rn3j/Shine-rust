#include "ogl_scene_object.h"

struct OGLRenderBatch {
    uchar storage[32];
    OGLRenderBatch() {}
    ~OGLRenderBatch() {}
};

extern "C" {
OGLSceneRenderEntry g_aSmd_bone_render_entries[512];
OGLRenderBatch g_aRenderBatches[1024];
}
