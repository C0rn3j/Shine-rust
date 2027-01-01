#include "ogl_smd.h"
#include "ogl_cvars.h"
#include "ogl_scene_counters.h"

extern "C" {
extern void* g_pCurrent_ogl_model;
extern int g_render_batch_vertex_count;
extern int g_render_batch_index_count;
extern float g_vDeform_center[3];
}

struct OGLSmdShadowElement {
    uchar pad_00[0x18];
    short bone_index;

    void BuildSmdSurfaceShadowBatch();
    void* BuildSmdSkinnedBoneVertices(OGLSmdModel* model, OGLSmdBone* bone);
};

static inline int BatchVertexCount() {
    return g_render_batch_vertex_count;
}

// 0x20019420
void OGLSmdShadowElement::BuildSmdSurfaceShadowBatch() {
    int old_verts = BatchVertexCount();
    int old_inds = g_render_batch_index_count;
    ++g_model_counters.bones;
    OGLSmdModel* model = (OGLSmdModel*)g_pCurrent_ogl_model;
    OGLSmdBone* bone = model->bones.data[bone_index];
    g_vDeform_center[0] = bone->center[0];
    g_vDeform_center[1] = bone->center[1];
    g_vDeform_center[2] = bone->center[2];
    if (!(bone->flags & 0x20) && !g_cvar_r_MotModelNoDeform.integer_value) {
        BuildSmdSkinnedBoneVertices(model, bone);
    }
    g_render_batch_vertex_count += bone->shadow_faces.count;
    g_render_batch_index_count += bone->batch_index_count;
    g_model_counters.vertices += g_render_batch_vertex_count - old_verts;
    g_model_counters.indices += g_render_batch_index_count - old_inds;
}
