#include "ogl_lightmap.h"
#include "ogl_flare.h"
#include "ogl_view.h"
#include "ogl_cvars.h"
#include "ogl_render_key.h"
#include "ogl_scene_entry.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
extern int g_nRender_frame_counter;
extern float g_flRender_scene_time;
}

int OGLLightFlareInstance::QueueDepthTestedSpriteIfVisible(
    OGLSceneRenderEntry* entity, OGLLightFlareElement* flare) {
    if (!g_cvar_r_Coronas.integer_value || !(g_pRenderer->feature_flags & 0x4000000)) return 1;
    Occlusion* view = &views[g_pRenderer->view_pass_index];
    float eye[4], clip[4], rgba[4], normalized[4], screen[2];
    TransformPointToClipCoordinates(entity->origin, g_OGLObjectTransformState.aModelview_matrix,
                                    g_OGLViewState.projection_matrix, eye, clip);
    for (int i = 0; i < 3; ++i)
        if (clip[i] >= clip[3] || clip[i] <= -clip[3]) return 1;
    ProjectClipPointToViewport(clip, &g_OGLViewState, normalized, screen);
    if (screen[0] < 0 || screen[0] > g_OGLViewState.viewport_width ||
        screen[1] < 0 || screen[1] > g_OGLViewState.viewport_height) return 1;
    if (view->frame != g_nRender_frame_counter - 1) {
        view->visible = 0;
        view->transition = g_OGLRenderFrameInput.scene_time - 2;
    }
    view->frame = g_nRender_frame_counter;
    float fade = -1;
    if (fade_start && fade_start <= g_flRender_scene_time + 0.01 && fade_end > g_flRender_scene_time) {
        float elapsed = g_flRender_scene_time - fade_start;
        if (elapsed < 0.25) fade = 1 - elapsed * 4;
        else {
            float remaining = fade_end - g_flRender_scene_time;
            fade = remaining < 1 ? 1 - remaining : 0;
        }
    }
    if (fade == -1) fade = 1;
    if (flare->rgb_style_mode == 3) {
        if (secondary_light_style >= 0) {
            fade = 1;
            float* style = g_OGLRenderFrameInput.lightstyle_colors[secondary_light_style];
            rgba[0] = style[0];
            rgba[1] = style[1];
            rgba[2] = style[2];
            rgba[3] = 1;
        } else {
            float* style = g_OGLRenderFrameInput.lightstyle_colors[light_style];
            rgba[0] = style[0];
            rgba[1] = style[1];
            rgba[2] = style[2];
            rgba[3] = 1;
        }
    } else {
        rgba[0] = color[0];
        rgba[1] = color[1];
        rgba[2] = color[2];
        rgba[3] = color[3];
        if (rgba[3] != 1) {
            rgba[0] *= rgba[3];
            rgba[1] *= rgba[3];
            rgba[2] *= rgba[3];
        }
    }
    if (fade != 1) {
        rgba[0] *= fade;
        rgba[1] *= fade;
        rgba[2] *= fade;
    }
    if (flare->emit_type == 0) {
        float x = g_OGLViewState.aOrigin[0] - entity->origin[0];
        float y = g_OGLViewState.aOrigin[1] - entity->origin[1];
        float z = g_OGLViewState.aOrigin[2] - entity->origin[2];
        float len2 = z*z + y*y + x*x;
        uint bits = 0x5f3759dfu - (*(uint*)&len2 >> 1);
        float inv = *(float*)&bits;
        inv = (1.5f - len2 * 0.5f * inv * inv) * inv;
        if (inv != 0) {
            x *= inv;
            y *= inv;
            z *= inv;
        }
        float dot = z * normal[2] + y * normal[1] + x * normal[0];
        rgba[0] *= dot;
        rgba[1] *= dot;
        rgba[2] *= dot;
    }
    rgba[0] = rgba[0] < 0 ? 0 : rgba[0] < 1 ? rgba[0] : 1;
    rgba[1] = rgba[1] < 0 ? 0 : rgba[1] < 1 ? rgba[1] : 1;
    rgba[2] = rgba[2] < 0 ? 0 : rgba[2] < 1 ? rgba[2] : 1;
    rgba[3] = rgba[3] < 0 ? 0 : rgba[3] < 1 ? rgba[3] : 1;
    view->rgba[0] = rgba[0];
    view->rgba[1] = rgba[1];
    view->rgba[2] = rgba[2];
    view->rgba[3] = rgba[3];
    view->x = (int)(g_OGLViewState.viewport_x + screen[0]);
    view->y = (int)(g_OGLViewState.viewport_y + screen[1]);
    view->depth = eye[2];
    int index = g_OGLRenderFrameInput.scene_entity_count;
    g_OGLRenderFrameInput.scene_entities[index] = entity;
    ++g_OGLRenderFrameInput.scene_entity_count;
    OGLEffector* effect = flare->flare_effector;
    OGLClientEffect* element = effect->client_effect;
    uint slot = g_render_key_queue_count++ & 0xffff;
    g_aRender_key_queue[slot].key = effect->render_sort_key | (index << 18);
    g_aRender_key_queue[slot].element = (uint)element;
    return 0;
}
