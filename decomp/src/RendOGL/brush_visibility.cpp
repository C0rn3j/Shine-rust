#include "ogl_surface_elements.h"
#include "ogl_render_key.h"
#include "ogl_cvars.h"

extern "C" {
extern OGLSceneRenderEntry* g_pCurrent_render_entity;
extern int g_nCurrent_scene_entity_index;
extern OGLRenderer* g_pRenderer;
extern OGLEffector* g_pShadow_volume_effector;
}

static inline void LocalView(OGLSceneRenderEntry* entity, float* view, float* local) {
    float* origin = entity->origin;
    float* axis = entity->aRender_axis;
    float x = view[0] - origin[0];
    float y = view[1] - origin[1];
    float z = view[2] - origin[2];
    local[0] = x * axis[0] + y * axis[1] + z * axis[2];
    local[1] = x * axis[3] + y * axis[4] + z * axis[5];
    local[2] = x * axis[6] + y * axis[7] + z * axis[8];
}

static inline void QueueBrushSurface(OGLSceneRenderEntry* entity, OGLBspSurfaceLightmap* surface,
                                     OGLClientEffect* element, uint& mask, int fog) {
    if ((entity->render_flags & 0x200) && surface->effector->sort_order != 1) {
        uint index = g_render_key_queue_count++ & 0xffff;
        g_aRender_key_queue[index].key = surface->effector->render_sort_key | (fog << 1) | (mask != 0);
        g_aRender_key_queue[index].element = (uint)element;
    } else {
        uint key = ((g_nCurrent_scene_entity_index << 17 | fog) << 1) | (mask != 0) |
                   surface->effector->render_sort_key;
        uint index = g_render_key_queue_count++ & 0xffff;
        g_aRender_key_queue[index].key = key;
        g_aRender_key_queue[index].element = (uint)element;
        if (g_cvar_r_Shadows.integer_value && g_pRenderer->stencil_bits > 4) {
            index = g_render_key_queue_count++ & 0xffff;
            g_aRender_key_queue[index].key = g_pShadow_volume_effector->render_sort_key |
                                             (g_nCurrent_scene_entity_index << 18);
            g_aRender_key_queue[index].element = (uint)element;
        }
    }
}

void OGLInlineBrushModel::CullAndQueueInlineBrushModel() {
    OGLSceneRenderEntry* entity = g_pCurrent_render_entity;
    float bounds[6], local[3];
    int rotated;
    if (entity->aRender_axis[0] == 1 && entity->aRender_axis[4] == 1 &&
        entity->aRender_axis[8] == 1) {
        rotated = 0;
        bounds[0] = bounds_min[0] + entity->origin[0];
        bounds[1] = bounds_min[1] + entity->origin[1];
        bounds[2] = bounds_min[2] + entity->origin[2];
        bounds[3] = bounds_max[0] + entity->origin[0];
        bounds[4] = bounds_max[1] + entity->origin[1];
        bounds[5] = bounds_max[2] + entity->origin[2];
    } else {
        rotated = 1;
        for (int i = 0; i < 3; ++i) {
            bounds[i] = entity->origin[i] - radius;
            bounds[i+3] = entity->origin[i] + radius;
        }
    }
    if (IsBoundsOutsideViewFrustum(bounds, bounds + 3)) return;
    int fog = FindFogVolume(bounds);
    if (rotated) LocalView(entity, g_OGLViewState.aOrigin, local);
    else {
        local[0] = g_OGLViewState.aOrigin[0] - entity->origin[0];
        local[1] = g_OGLViewState.aOrigin[1] - entity->origin[1];
        local[2] = g_OGLViewState.aOrigin[2] - entity->origin[2];
    }
    OGLBspSurfaceLightmap* surface = g_pBsp_world->surfaces.data + first_surface;
    for (int i = 0; i < surface_count; ++i, ++surface) {
        OGLClientEffect* element = surface->element;
        if (!element) continue;
        if (element->kind == 2) {
            // Disabling curves ends the whole submodel traversal at the first curve.
            if (!g_cvar_r_Curves.integer_value) return;
            OGLCurveRenderElement* curve = (OGLCurveRenderElement*)element;
            if (curve->TestCurveBoundsVisibility()) continue;
            curve->AccumulateCurveIntersectingLightMask((1u << g_OGLRenderFrameInput.light_count) - 1);
            QueueBrushSurface(entity, surface, curve, curve->curve_light_mask, fog);
        } else if (element->kind == 1) {
            OGLFaceRenderElement* face = (OGLFaceRenderElement*)element;
            float distance = local[0]*face->plane.normal[0] + local[1]*face->plane.normal[1] +
                             local[2]*face->plane.normal[2] - face->plane.distance;
            if (distance > 0.031) {
                face->AccumulatePlaneIntersectingLightMask((1u << g_OGLRenderFrameInput.light_count) - 1);
                QueueBrushSurface(entity, surface, face, face->light_mask, fog);
            }
        }
    }
}
