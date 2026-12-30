#include "ogl_smd.h"
#include "ogl_scene_entry.h"
#include "ogl_view.h"
#include "ogl_cvars.h"

extern "C" {
extern OGLSceneRenderEntry* g_pCurrent_render_entity;
extern int g_nDisable_smd_lod_and_cull;
double __cdecl sqrt(double);
#pragma intrinsic(sqrt)
}

void OGLSmdModel::CullAndQueueInlineBrushModel() {
    try {
        if (!loaded || g_cvar_r_NoMotModel.integer_value) return;
        OGLSceneRenderEntry* entity = g_pCurrent_render_entity;
        if (entity->entity_flags & 0x800) {
            if (!g_cvar_r_Hand.integer_value || (g_OGLViewState.flags & 1)) return;
        }
        int lod;
        if (g_nDisable_smd_lod_and_cull) {
            lod = 0;
        } else {
            float x = g_OGLObjectTransformState.aLocal_view_origin[0] - entity->origin[0];
            float y = g_OGLObjectTransformState.aLocal_view_origin[1] - entity->origin[1];
            float z = g_OGLObjectTransformState.aLocal_view_origin[2] - entity->origin[2];
            float squared = x*x + y*y + z*z;
            float dist = (float)sqrt(squared);
            double bias = g_cvar_r_MotModelLodBias.numeric_value;
            lod = (int)(dist / bias);
        }
        OGLSmdModel* model = this;
        for (int i = 0; i < lod && model->next_lod; ++i)
            model = model->next_lod;
        UpdateAndQueueSmdModel(model);
    } OGL_CATCH("CRModelMotion::mfOcclude")
}
