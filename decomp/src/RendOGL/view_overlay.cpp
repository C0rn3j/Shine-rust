#include "ogl_lightmap.h"
#include "ogl_calls.h"
#include "ogl_trace.h"
#include "ogl_color.h"
#include "ogl_shader_eval.h"

extern "C" {
extern float g_aVec3_zero[3];
extern void* g_pSpecial_render_entity;
extern int g_nRender_frame_counter, g_nGl_cull_face_mode;
int g_nSun_flare_last_frame;
float g_flSun_flare_intensity;
float __cdecl ClampFloatToRange(float, float, float);
}

static inline OGLTextureInfo* FindOverlayTexture(OGLEffector* effect) {
    int i, j = -1;
    int count = effect->layers.count;
    uint special = effect->render_flags & 0x40;
    for (i = 0; i < count; ++i) {
        OGLEffectorLayer& layer = effect->layers[i];
        for (j = 0; j < layer.texture_layers.count; ++j) {
            OGLTextureLayer* map = layer.texture_layers[j];
            if (special) {
                if (map->texgen[3]) goto found;
            } else if (map->current_texture || (map->animation && !map->texgen[2])) goto found;
        }
    }
found:
    if (i == count || j == effect->layers[i].texture_layers.count) return 0;
    OGLTextureLayer* map = effect->layers[i].texture_layers[j];
    if (map->current_texture) return map->current_texture;
    if (map->animation && !map->current_texture) return map->animation->first_texture;
    return 0;
}

void OGLRenderer::DrawViewEnvironmentalOverlay() {
    OGLColorRGBA color;
    int active = 0;
    if (g_OGLRenderFrameInput.contents & 0x38) {
        float* origin = g_OGLRenderFrameInput.origin;
        float above[3] = { origin[0], origin[1], origin[2] + 500 };
        OGLTraceResult trace;
        trace = g_pfnEngine_trace(above, g_aVec3_zero, g_aVec3_zero, origin,
                                  g_pSpecial_render_entity, 0x38);
        if (trace.fraction < 1 && trace.surface && trace.surface->effector) {
            OGLTextureInfo* texture = FindOverlayTexture(trace.surface->effector);
            if (texture) {
                float* rgb = texture->average_rgb;
                color = OGLColorRGBA(rgb[0], rgb[1], rgb[2], 0.4f);
                active = 1;
            }
        }
    }
    if (g_nSun_flare_last_frame == g_nRender_frame_counter && g_flSun_flare_intensity >= 0.75) {
        if (!active) {
            color = OGLColorRGBA(0.847059f, 0.847059f, 0.74902f,
                                 (float)(2 * g_flSun_flare_intensity - 1.5));
            active = 1;
        } else {
            color.r += 0.6;
            color.g += 0.6;
            color.b += 0.6;
            color.a += 2 * g_flSun_flare_intensity - 1.5;
        }
    }
    if (!active) return;
    color.r = ClampColorChannel(color.r, 0, 1);
    color.g = ClampFloatToRange(color.g, 0, 1);
    color.b = ClampFloatToRange(color.b, 0, 1);
    color.a = ClampFloatToRange(color.a, 0, 1);
    if (g_nGl_cull_face_mode != 2) {
        glDisable(0xb44);
        g_nGl_cull_face_mode = 2;
    }
    BindTexture2DCached(white_texture->texture_handle);
    glLoadIdentity();
    glColor4fv(&color.r);
    OpenGLApplyPackedRenderState(0x10065);
    glBegin(7);
    glVertex3f(-100, 100, -10);
    glVertex3f(100, 100, -10);
    glVertex3f(100, -100, -10);
    glVertex3f(-100, -100, -10);
    glEnd();
}
