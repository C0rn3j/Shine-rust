#include "ogl_branch.h"
#include "ogl_lightmap.h"
#include "ogl_render_key.h"
#include "ogl_cvars.h"
#include "ogl_scene_object.h"
#include "ogl_tagged_new.h"

extern "C" {
int DAT_20214528[10];
}

static inline void QueueBranchMesh(OGLClientEffect* mesh, OGLEffector* effect, int entity) {
    uint slot = g_render_key_queue_count++ & 0xffff;
    g_aRender_key_queue[slot].key = effect->render_sort_key | (entity << 18);
    g_aRender_key_queue[slot].element = (uint)mesh;
}

int OGLProceduralBranch::Slot08(uint object, uint) {
    if (!g_cvar_r_Trees.integer_value) return 1;
    OGLSceneRenderEntry* entity = (OGLSceneRenderEntry*)object;
    float point[3];
    point[0] = center[0] + entity->origin[0];
    point[1] = center[1] + entity->origin[1];
    point[2] = center[2] + entity->origin[2];
    ++DAT_20214528[0];
    int result = ClassifySphereAgainstViewFrustum(point, radius);
    if (result == 2) {
        ++DAT_20214528[6];
        return 1;
    }
    if (result == 1) {
        ++DAT_20214528[5];
        float bounds[6];
        bounds[0] = mins[0] + entity->origin[0];
        bounds[1] = mins[1] + entity->origin[1];
        bounds[2] = mins[2] + entity->origin[2];
        bounds[3] = maxs[0] + entity->origin[0];
        bounds[4] = maxs[1] + entity->origin[1];
        bounds[5] = maxs[2] + entity->origin[2];
        result = ClassifyTransformedBoundsAgainstFrustum(bounds);
        if (result == 2) {
            ++DAT_20214528[9];
            return 1;
        }
        if (result == 0) ++DAT_20214528[7];
        else ++DAT_20214528[8];
    } else ++DAT_20214528[4];
    int index = g_OGLRenderFrameInput.scene_entity_count;
    g_OGLRenderFrameInput.scene_entities[index] = entity;
    ++g_OGLRenderFrameInput.scene_entity_count;
    QueueBranchMesh(detail_mesh, leaves, index);
    QueueBranchMesh(circular_mesh, bark, index);
    return 1;
}

void* OGLProceduralBranch::EmitInstance(int effect, int surface, int source) {
    OGLEffector* owner = (OGLEffector*)effect;
    float origin[3];
    float* p = (float*)(source + 0x40);
    origin[0] = p[0];
    origin[1] = p[1];
    origin[2] = p[2];
    OGLSceneObject* object = new ("new CCObject") OGLSceneObject;
    object->origin[0] = origin[0];
    object->origin[1] = origin[1];
    object->origin[2] = origin[2];
    object->aRender_axis[8] = object->aRender_axis[4] = object->aRender_axis[0] = 1;
    object->render_flags = 0x200;
    object->client_effect = owner->client_effect;
    ((OGLBspSurfaceLightmap*)surface)->client = object;
    return owner->client_effect;
}
