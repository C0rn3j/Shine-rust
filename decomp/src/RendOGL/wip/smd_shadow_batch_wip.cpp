#include "ogl_smd.h"
#include "ogl_cvars.h"

extern "C" {
extern int DAT_2017eae8;
extern int DAT_2017ead8;
extern int DAT_2017eadc;
extern OGLVec3 DAT_205427c8;
extern OGLSmdModel* g_pCurrent_ogl_model;
extern int g_render_batch_vertex_count;
extern int g_render_batch_index_count;

void __stdcall BuildSmdSkinnedBoneVertices(OGLSmdModel* model, OGLSmdBone* bone);

// 0x20019420: BuildSmdSurfaceShadowBatch
void __fastcall BuildSmdSurfaceShadowBatch(void* element) {
    int old_verts = g_render_batch_vertex_count;
    int old_inds = g_render_batch_index_count;
    DAT_2017eae8++;
    OGLSmdModel* model = g_pCurrent_ogl_model;
    OGLSmdBone* bone = model->bones.data[*(short*)((uchar*)element + 0x18)];
    DAT_205427c8 = *(OGLVec3*)bone->center;
    if (!(bone->flags & 0x20) && !g_cvar_r_MotModelNoDeform.integer_value) {
        BuildSmdSkinnedBoneVertices(model, bone);
    }
    g_render_batch_vertex_count += bone->shadow_faces.count;
    g_render_batch_index_count += bone->batch_index_count;
    DAT_2017ead8 += g_render_batch_vertex_count - old_verts;
    DAT_2017eadc += g_render_batch_index_count - old_inds;
}
}
