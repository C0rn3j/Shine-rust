#include "ogl_view.h"
#include "ogl_lightmap.h"
#include "ogl_scene_entry.h"
#include "ogl_flare.h"

extern "C" {
extern float g_flRender_scene_time;
}

struct OGLCF { float r, g, b, a; };

struct OGLPolyBlendSprite {
    void** vtable;
    int kind;
    int default_1;
    int is_surface;
    uint dlight_mask;
    int dlight_frame;
    float width;
    float height;
    int orient_count;
    void* orient_ptrs[16];
    int rgb_style;
    int alpha_style;
    int sprite_type;
    float rgb_decay_duration;
    float alpha_decay_duration;
    float rgb_decay_start;
    float rgb_decay_end;
    float alpha_decay_start;
    float alpha_decay_end;

    int ComputeSpritePositionAndColor(OGLSceneObject* entity, float* position_out, OGLCF& color_out);
};

int OGLPolyBlendSprite::ComputeSpritePositionAndColor(
    OGLSceneObject* entity, float* position_out, OGLCF& color_out
) {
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

    OGLCF c;
    c.r = entity->rgba.b[0] * (1.0f / 255.0f);
    c.g = entity->rgba.b[1] * (1.0f / 255.0f);
    c.b = entity->rgba.b[2] * (1.0f / 255.0f);
    c.a = entity->rgba.b[3] * (1.0f / 255.0f);
    color_out = c;

    if (color_out.b + color_out.g + color_out.r == 0.0f) {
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
        color_out.a = ls[3];
        color_out.a = 1.0f;
        return 1;
    }
    switch (rgb_style) {
    case 0: break;
    case 1:
        color_out.a = 1.0f;
        color_out.r = color_out.g = color_out.b = 0.988235f;
        color_out.r = color_out.g = color_out.b = ((g_flRender_scene_time - entity->flStart_time) / rgb_decay_duration) * 0.988235f;
        break;
    default:
        color_out.a = 1.0f;
        color_out.r = color_out.g = color_out.b = 0.988235f;
        break;
    }
    switch (alpha_style) {
    case 0: break;
    case 1: {
        float t;
        if (g_flRender_scene_time - 0.001 > alpha_decay_duration + entity->flStart_time) t = 1.0f;
        else t = (g_flRender_scene_time - entity->flStart_time) / alpha_decay_duration;
        color_out.a = (alpha_decay_end - alpha_decay_start) * t + alpha_decay_start;
        break;
    }
    }

    return 1;
}
