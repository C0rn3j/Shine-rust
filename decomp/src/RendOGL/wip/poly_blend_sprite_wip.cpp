#include "ogl_view.h"
#include "ogl_lightmap.h"
#include "ogl_scene_entry.h"
#include "ogl_flare.h"
#include "ogl_poly_blend.h"
#include "ogl_color.h"

extern "C" {
extern float g_flRender_scene_time;
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memcpy)
}

int OGLPolyBlendSelf::ComputeSpritePositionAndColor(void* object, float* position_out, float* color) {
    OGLSceneObject* entity = (OGLSceneObject*)object;
    OGLColorRGBA& color_out = *(OGLColorRGBA*)color;
    if (entity->entity_flags & 0x40) {
        position_out[0] = g_aGlobal_sun_dir[0] * 2000.0f + g_OGLViewState.aOrigin[0];
        position_out[1] = g_aGlobal_sun_dir[1] * 2000.0f + g_OGLViewState.aOrigin[1];
        position_out[2] = g_aGlobal_sun_dir[2] * 2000.0f + g_OGLViewState.aOrigin[2];
    } else if (entity->entity_flags & 0x80) {
        position_out[0] = g_OGLObjectTransformState.aLocal_view_origin[0] + entity->origin[0];
        position_out[1] = g_OGLObjectTransformState.aLocal_view_origin[1] + entity->origin[1];
        position_out[2] = g_OGLObjectTransformState.aLocal_view_origin[2] + entity->origin[2] + 2000.0f;
    } else {
        position_out[0] = entity->origin[0];
        position_out[1] = entity->origin[1];
        position_out[2] = entity->origin[2];
    }

    OGLColorRGBA c;
    c.r = entity->rgba.b[0] * (1.0f / 255.0f);
    c.g = entity->rgba.b[1] * (1.0f / 255.0f);
    c.b = entity->rgba.b[2] * (1.0f / 255.0f);
    c.a = entity->rgba.b[3] * (1.0f / 255.0f);
    // VC6 keeps red and green on the x87 stack and copies blue and alpha as words.
    color_out.r = c.r;
    color_out.g = c.g;
    memcpy(&color_out.b, &c.b, 2 * sizeof(float));
    const volatile OGLColorRGBA& stored = color_out;
    if (stored.b + stored.g + stored.r == 0.0f) {
        color_out.r = 1.0f;
        color_out.g = 1.0f;
        color_out.b = 1.0f;
        color_out.a = 1.0f;
    }

    if (entity->render_flags & 0x80) {
        entity->light_flare->ComputeDepthOccludedSpriteColor(&color_out.r);
        if (color_out.a == 0.0f) {
            return 0;
        }
        float alpha = color_out.a;
        color_out.a = 1.0f;
        color_out.r *= alpha;
        color_out.g *= alpha;
        color_out.b *= alpha;
        return 1;
    }

    if (!rgb_style && !alpha_style) {
        float* ls = g_OGLRenderFrameInput.lightstyle_colors[*((uchar*)entity + 0x9c)];
        color_out.r = ls[0];
        color_out.g = ls[1];
        color_out.b = ls[2];
        // The original copies all four channels before forcing opaque alpha.
        ((volatile OGLColorRGBA&)color_out).a = ls[3];
        color_out.a = 1.0f;
        return 1;
    }
    if (rgb_style) {
        color_out.a = 1.0f;
        color_out.b = color_out.g = color_out.r = 0.988235f;
        if (rgb_style == 1) {
            color_out.b = color_out.g = color_out.r =
                ((g_flRender_scene_time - entity->flStart_time) / rgb_decay_duration) * 0.988235f;
        }
    }
    if (alpha_style) {
        if (alpha_style == 1) {
            float t;
            if (entity->flStart_time + alpha_decay_duration < g_flRender_scene_time - 0.001) t = 1.0f;
            else t = (g_flRender_scene_time - entity->flStart_time) / alpha_decay_duration;
            color_out.a = (alpha_decay_end - alpha_decay_start) * t + alpha_decay_start;
        }
    }

    return 1;
}
