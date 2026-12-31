#include "ogl_smd.h"
#include "ogl_cvars.h"

extern "C" {
extern int DAT_2017eae8;
extern int DAT_2017ead8;
extern int DAT_2017eadc;
extern float DAT_205427c8;
extern float DAT_205427cc;
extern float DAT_205427d0;
extern OGLSmdModel* g_pCurrent_ogl_model;
extern int g_render_batch_vertex_count;
extern int g_render_batch_index_count;

void __stdcall BuildSmdSkinnedBoneVertices(OGLSmdModel* model, OGLSmdBone* bone);

// 0x20019420: BuildSmdSurfaceShadowBatch (variant: check !cvar first, inline delta)
void __fastcall BuildSmdSurfaceShadowBatch(void* element) {
    int old_verts = g_render_batch_vertex_count;
    int old_inds = g_render_batch_index_count;
    DAT_2017eae8++;
    OGLSmdBone* bone = g_pCurrent_ogl_model->bones.data[*(short*)((uchar*)element + 0x18)];
    DAT_205427c8 = bone->center[0];
    DAT_205427cc = bone->center[1];
    DAT_205427d0 = bone->center[2];
    if (!(bone->flags & 0x20) && !g_cvar_r_MotModelNoDeform.integer_value) {
        BuildSmdSkinnedBoneVertices(g_pCurrent_ogl_model, bone);
    }
    g_render_batch_vertex_count += bone->shadow_faces.count;
    g_render_batch_index_count += bone->batch_index_count;
    DAT_2017ead8 += g_render_batch_vertex_count - old_verts;
    DAT_2017eadc += g_render_batch_index_count - old_inds;
}
}
