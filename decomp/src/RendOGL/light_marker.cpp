#include "ogl_calls.h"
#include "ogl_view.h"
#include "ogl_renderer.h"

extern "C" {
double __cdecl sin(double);
double __cdecl cos(double);
#pragma intrinsic(sin, cos)
}

void OGLRenderer::DrawDynamicLightDebugMarker(OGLDynamicLight* light) {
    float radius = (float)(light->radius * 0.35);
    float v[3];
    v[0] = light->world_position[0] - g_OGLViewState.aOrigin[0];
    v[1] = light->world_position[1] - g_OGLViewState.aOrigin[1];
    v[2] = light->world_position[2] - g_OGLViewState.aOrigin[2];
    glBegin(6);
    glColor3f((float)(light->color_rgb[0] * 0.2), (float)(light->color_rgb[1] * 0.2),
              (float)(light->color_rgb[2] * 0.2));
    for (int i = 0; i < 3; ++i)
        v[i] = light->world_position[i] - radius * g_OGLViewState.aForward[i];
    glVertex3fv(v);
    glColor3f(0, 0, 0);
    for (int j = 16; j >= 0; --j) {
        float s = (float)sin(j * (3.141592653589793 / 8));
        float c = (float)cos(j * (3.141592653589793 / 8));
        for (i = 0; i < 3; ++i) {
            float lateral = -c * g_OGLViewState.right[i];
            float vertical = s * g_OGLViewState.up[i];
            v[i] = light->world_position[i] + radius * (lateral + vertical);
        }
        glVertex3fv(v);
    }
    glEnd();
}
