#include "ogl_smm.h"
#include "ogl_cvars.h"
#include "ogl_render_key.h"

extern "C" {
extern OGLSceneRenderEntry* g_pCurrent_render_entity;
extern int g_nCurrent_scene_entity_index;
int DAT_2012ecb4;
double __cdecl sqrt(double);
}

int OGLSmmModel::CullMeshModelAgainstFrustum(float (*corners)[3], OGLSceneRenderEntry* entity) {
    // Both frame indices are fixed at zero. The two-frame path survives in VC6.
    int frame = 0, oldframe = 0;
    if (frame >= frames.count)
        g_pEngine_import->methods->log(g_pEngine_import, 3,
            "CRModelMesh::mfCullModel: no such frame %i", frame);
    if (oldframe >= frames.count)
        g_pEngine_import->methods->log(g_pEngine_import, 3,
            "CRModelMesh::mfCullModel: no such oldframe %i", oldframe);

    OGLSmmFrame* current = &frames[frame];
    OGLSmmFrame* previous = &frames[oldframe];
    float mins[3], maxs[3];
    if (current == previous) {
        for (int i = 0; i < 3; ++i) {
            mins[i] = current->translation[i];
            maxs[i] = current->translation[i] + current->scale[i] * 255;
        }
    } else {
        float current_min[3], current_max[3], previous_min[3], previous_max[3];
        for (int i = 0; i < 3; ++i) {
            float extent = previous->scale[i] * 255;
            current_min[i] = current->translation[i];
            current_max[i] = current->translation[i] + current->scale[i] * 255;
            previous_min[i] = previous->translation[i];
            previous_max[i] = extent;
            previous_max[i] += previous->translation[i];
            mins[i] = current_min[i] < previous_min[i] ? current_min[i] : previous_min[i];
            maxs[i] = current_max[i] > previous_max[i] ? current_max[i] : previous_max[i];
        }
    }

    for (int i = 0; i < 8; ++i) {
        if (i & 1) corners[i][0] = mins[0]; else corners[i][0] = maxs[0];
        if (i & 2) corners[i][1] = mins[1]; else corners[i][1] = maxs[1];
        if (i & 4) corners[i][2] = mins[2]; else corners[i][2] = maxs[2];
    }
    for (i = 0; i < 8; ++i) {
        float x = corners[i][0], y = corners[i][1], z = corners[i][2];
        float* axis = entity->aRender_axis;
        corners[i][0] = x * axis[0] + y * axis[1] + z * axis[2];
        float yz = z * axis[5] + y * axis[4];
        corners[i][1] = yz + x * axis[3];
        corners[i][2] = x * axis[6] + y * axis[7] + z * axis[8];
        corners[i][0] += entity->origin[0];
        corners[i][1] += entity->origin[1];
        corners[i][2] += entity->origin[2];
    }

    int outside = -1;
    for (i = 0; i < 8; ++i) {
        int mask = 0;
        for (int j = 0; j < 4; ++j) {
            OGLPlane* plane = &g_OGLViewState.frustum_planes[j];
            float distance = plane->normal[0] * corners[i][0] +
                             plane->normal[1] * corners[i][1] +
                             plane->normal[2] * corners[i][2] - plane->distance;
            if (distance < 0) mask |= 1 << j;
        }
        outside &= mask;
    }
    return outside != 0;
}

void OGLSmmModel::CullAndQueueInlineBrushModel() {
    try {
        if (!loaded) return;
        OGLSceneRenderEntry* entity = g_pCurrent_render_entity;
        if (g_cvar_r_NoMeshModel.integer_value) return;
        if (entity->entity_flags & 0x800) {
            if (!g_cvar_r_Hand.integer_value || (g_OGLViewState.flags & 1)) return;
        }

        float x = g_OGLObjectTransformState.aLocal_view_origin[0] - entity->origin[0];
        float y = g_OGLObjectTransformState.aLocal_view_origin[1] - entity->origin[1];
        float z = g_OGLObjectTransformState.aLocal_view_origin[2] - entity->origin[2];
        float squared = x*x + y*y + z*z;
        float distance = (float)sqrt(squared);
        double bias = g_cvar_r_MeshModelLodBias.numeric_value;
        int lod = (int)(distance / bias);
        OGLSmmModel* model = this;
        for (int i = 0; i < lod && model->next_lod; ++i)
            model = model->next_lod;

        float corners[8][3];
        if (model->CullMeshModelAgainstFrustum(corners, entity)) return;
        ++DAT_2012ecb4;
        OGLSmmMeshRenderElement* mesh = model->mesh;
        if (mesh) {
            uint key = ((g_nCurrent_scene_entity_index << 17 | model->fog_volume_index) << 1) |
                       model->effector->render_sort_key;
            uint index = g_render_key_queue_count++ & 0xffff;
            g_aRender_key_queue[index].key = key;
            g_aRender_key_queue[index].element = (uint)mesh;
        }
    } OGL_CATCH("CRModelMesh::mfOcclude")
}
