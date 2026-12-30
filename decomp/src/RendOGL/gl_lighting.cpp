#include "ogl_calls.h"
#include "ogl_effector.h"
#include "ogl_lightmap.h"
#include "ogl_view.h"

void OGLRenderer::ConfigureAndEnableGlLight(int index, float* position, float* diffuse,
        float* specular, float constant, float linear, float quadratic) {
    float ambient[4] = {0.4f, 0.4f, 0.4f, 1};
    uint light = 0x4000 + index;
    glLightModelfv(0xb53, ambient);
    glLightModeli(0xb51, 1);
    glLightfv(light, 0x1203, position);
    glLightfv(light, 0x1201, diffuse);
    glLightfv(light, 0x1202, specular);
    glLightf(light, 0x1207, constant);
    glLightf(light, 0x1208, linear);
    glLightf(light, 0x1209, quadratic);
    glEnable(light);
    enabled_light_mask |= 1u << (light & 31);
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
    if (g_pActive_sun_flare) {
        float position[4], diffuse[4], specular[4];
        position[0] = g_aGlobal_sun_dir[0];
        position[1] = g_aGlobal_sun_dir[1];
        position[2] = g_aGlobal_sun_dir[2];
        position[3] = 0;
        specular[0] = specular[1] = specular[2] = specular[3] = 1;
        diffuse[0] = diffuse[1] = diffuse[2] = diffuse[3] = 1;
        ConfigureAndEnableGlLight(0, position, diffuse, specular, 0, 0, 0);
    }
    float position[4], specular[4], diffuse[4];
    position[3] = 1;
    for (int i = 0; i < g_OGLRenderFrameInput.light_count; ++i) {
        OGLDynamicLight* light = &g_OGLRenderFrameInput.lights[i];
        if (light->flags & 1) continue;
        position[0] = light->world_position[0];
        position[1] = light->world_position[1];
        position[2] = light->world_position[2];
        diffuse[0] = light->color_rgb[0];
        diffuse[1] = light->color_rgb[1];
        diffuse[2] = light->color_rgb[2];
        specular[0] = specular[1] = specular[2] = specular[3] = 1;
        diffuse[3] = 1;
        ConfigureAndEnableGlLight(i + 1, position, diffuse, specular, 0, 1, 0.1f);
    }
    if (enabled_light_mask) glEnable(0xb50);
}
