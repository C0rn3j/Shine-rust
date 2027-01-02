#include "ogl_calls.h"
#include "ogl_effector.h"
#include "ogl_lightmap.h"
#include "ogl_view.h"

void OGLRenderer::ConfigureAndEnableGlLight(int index, float* position, float* diffuse,
        float* specular, float constant, float linear, float quadratic) {
    float ambient[4] = {0.4f, 0.4f, 0.4f, 1};
    index += 0x4000;
    glLightModelfv(0xb53, ambient);
    glLightModeli(0xb51, 1);
    glLightfv(index, 0x1203, position);
    glLightfv(index, 0x1201, diffuse);
    glLightfv(index, 0x1202, specular);
    glLightf(index, 0x1207, constant);
    glLightf(index, 0x1208, linear);
    glLightf(index, 0x1209, quadratic);
    glEnable(index);
    // The original relies on x86 SHL masking the GL_LIGHT0-based count.
    // A shift by this many bits is undefined in portable C++.
    enabled_light_mask |= 1u << index;
}

void OGLRenderer::ApplyOpenGLDynamicLights(int enable) {
    if (!enable) {
        if (enabled_light_mask) {
            glDisable(0xb50);
            for (int i = 0; i < 8; ++i)
                if (enabled_light_mask & (1 << i)) glDisable(0x4000 + i);
        }
        enabled_light_mask = 0;
        return;
    }
    // The sun direction and the point lights' specular color share a slot.
    struct {
        float sunSpecular[4], diffuse[4];
        union { float direction[4]; float specular[4]; };
        float position[4];
    } values;
    if (g_pActive_sun_flare) {
        values.direction[0] = g_aGlobal_sun_dir[0];
        values.direction[1] = g_aGlobal_sun_dir[1];
        values.direction[2] = g_aGlobal_sun_dir[2];
        values.direction[3] = 0;
        values.sunSpecular[0] = values.sunSpecular[1] = values.sunSpecular[2] = values.sunSpecular[3] = 1;
        values.diffuse[0] = values.diffuse[1] = values.diffuse[2] = values.diffuse[3] = 1;
        ConfigureAndEnableGlLight(0, values.direction, values.diffuse, values.sunSpecular, 0, 0, 0);
    }
    values.position[3] = 1;
    for (int i = 0; i < g_OGLRenderFrameInput.light_count; ++i) {
        OGLDynamicLight* light = &g_OGLRenderFrameInput.lights[i];
        if (light->flags & 1) continue;
        values.position[0] = light->world_position[0];
        values.position[1] = light->world_position[1];
        values.position[2] = light->world_position[2];
        values.diffuse[0] = light->color_rgb[0];
        values.diffuse[1] = light->color_rgb[1];
        values.diffuse[2] = light->color_rgb[2];
        values.specular[0] = values.specular[1] = values.specular[2] = values.specular[3] = 1;
        values.diffuse[3] = 1;
        ConfigureAndEnableGlLight(i + 1, values.position, values.diffuse, values.specular, 0, 1, 0.1f);
    }
    if (enabled_light_mask) glEnable(0xb50);
}
