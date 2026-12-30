#include "ogl_surface_elements.h"
#include "ogl_effector.h"
#include "ogl_cvars.h"
#include "ogl_render_key.h"

extern "C" {
extern int DAT_203c06e0[10], DAT_203c0748[6];
extern int g_nRender_frame_counter;
double __cdecl sqrt(double);
}

int OGLCurveRenderElement::TestCurveBoundsVisibility() {
    ++DAT_203c06e0[0];
    int result = ClassifySphereAgainstViewFrustum(center, radius);
    if (result == 2) {
        ++DAT_203c06e0[6];
        return 1;
    }
    if (result == 1) {
        ++DAT_203c06e0[5];
        result = ClassifyTransformedBoundsAgainstFrustum(mins);
        if (result == 2) {
            ++DAT_203c06e0[9];
            return 1;
        }
        if (result == 0) ++DAT_203c06e0[7];
        else ++DAT_203c06e0[8];
    } else ++DAT_203c06e0[4];
    return 0;
}

static inline void QueueElement(OGLClientEffect* element, OGLEffector* effect, int fog, int lit) {
    uint index = g_render_key_queue_count++ & 0xffff;
    g_aRender_key_queue[index].key = effect->render_sort_key | (fog << 1) | lit;
    g_aRender_key_queue[index].element = (uint)element;
}

void OGLCurveRenderElement::QueueSurfaceWithLights(OGLBspSurfaceLightmap* surface, uint mask) {
    if (!g_cvar_r_Curves.integer_value || TestCurveBoundsVisibility()) return;
    if (light_frame != g_nRender_frame_counter) {
        light_frame = g_nRender_frame_counter;
        curve_light_mask = 0;
    }
    if (mask) AccumulateCurveIntersectingLightMask(mask);
    QueueElement(this, surface->effector, surface->fog, curve_light_mask != 0);
    if (surface->style_count) g_pLightmap_manager->QueueLightmapIfStylesChanged(surface);
}

void OGLCurveRenderElement::QueueSurface(OGLBspSurfaceLightmap* surface) {
    if (!g_cvar_r_Curves.integer_value || TestCurveBoundsVisibility()) return;
    curve_light_mask = 0;
    QueueElement(this, surface->effector, surface->fog, 0);
    if (surface->style_count) g_pLightmap_manager->QueueLightmapIfStylesChanged(surface);
}

static inline int CullFace(OGLPlane* plane, OGLEffector* effect) {
    int mode = effect->cull_mode;
    ++DAT_203c0748[0];
    if (mode == 2) return 0;
    float dot = g_OGLObjectTransformState.aLocal_view_origin[0] * plane->normal[0] +
                g_OGLObjectTransformState.aLocal_view_origin[1] * plane->normal[1] +
                g_OGLObjectTransformState.aLocal_view_origin[2] * plane->normal[2];
    if (!mode) {
        if (dot < plane->distance - 8) return 1;
    } else if (dot > plane->distance + 8) return 1;
    return 0;
}

static inline void UpdateSunDirection(OGLFaceRenderElement* face, OGLEffector* effect) {
    if (g_pActive_sun_flare && (effect->render_flags & 0x200)) {
        float point[3];
        face->ComputeCenter(point);
        g_aGlobal_sun_dir[0] = point[0] - g_OGLViewState.aOrigin[0];
        g_aGlobal_sun_dir[1] = point[1] - g_OGLViewState.aOrigin[1];
        g_aGlobal_sun_dir[2] = point[2] - g_OGLViewState.aOrigin[2];
        float length = (float)sqrt(g_aGlobal_sun_dir[0]*g_aGlobal_sun_dir[0] +
                                   g_aGlobal_sun_dir[1]*g_aGlobal_sun_dir[1] +
                                   g_aGlobal_sun_dir[2]*g_aGlobal_sun_dir[2]);
        if (length) {
            float scale = 1.0f / length;
            g_aGlobal_sun_dir[0] *= scale;
            g_aGlobal_sun_dir[1] *= scale;
            g_aGlobal_sun_dir[2] *= scale;
        }
    }
}

void OGLFaceRenderElement::QueueSurface(OGLBspSurfaceLightmap* surface) {
    OGLEffector* effect = surface->effector;
    if (CullFace(&plane, effect)) return;
    ++DAT_203c0748[1];
    light_mask = 0;
    UpdateSunDirection(this, effect);
    QueueElement(this, effect, surface->fog, 0);
    if (surface->style_count) g_pLightmap_manager->QueueLightmapIfStylesChanged(surface);
}

void OGLFaceRenderElement::QueueSurfaceWithLights(OGLBspSurfaceLightmap* surface, uint mask) {
    OGLEffector* effect = surface->effector;
    if (CullFace(&plane, effect)) return;
    ++DAT_203c0748[1];
    if (light_frame != g_nRender_frame_counter) {
        light_frame = g_nRender_frame_counter;
        light_mask = 0;
    }
    if (mask) AccumulatePlaneIntersectingLightMask(mask);
    UpdateSunDirection(this, effect);
    QueueElement(this, effect, surface->fog, light_mask != 0);
    if (surface->style_count) g_pLightmap_manager->QueueLightmapIfStylesChanged(surface);
}

int OGLFaceRenderElement::TransformElementMatrixRows(float* a, float* b, float* out_a,
                                                     float* out_b, int limit) {
    for (int i = 0; i < vertex_count; ++i) {
        if (i == limit) break;
        for (int j = 0; j < 4; ++j)
            out_a[i*4+j] = a[j] * vertices[i].position[0] + a[j+4] * vertices[i].position[1]
                         + a[j+8] * vertices[i].position[2] + a[j+12];
    }
    for (int k = 0; k < vertex_count; ++k) {
        if (k == limit) break;
        for (int j = 0; j < 4; ++j) {
            float m3 = b[j+12];
            out_b[k*4+j] = b[j] * out_a[k*4] + b[j+4] * out_a[k*4+1]
                         + b[j+8] * out_a[k*4+2] + m3 * out_a[k*4+3];
        }
    }
    return vertex_count;
}
