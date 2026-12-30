#include "ogl_bind.h"
#include "ogl_cvars.h"
#include "ogl_texture.h"

extern "C" {
extern int g_nRender_frame_counter;
int g_nLast_stencil_shadow_frame;
}

void OGLRenderer::DrawStencilShadowFullscreenOverlay() {
    if (!g_cvar_r_Shadows.integer_value || stencil_bits < 4 ||
        g_nLast_stencil_shadow_frame != g_nRender_frame_counter) return;
    glEnable(0xb90);
    glStencilFunc(0x205, 0, 255);
    glDisable(0x3000);
    SetCullModeCached(2);
    BindTexture2DImpl(this, white_texture->texture_handle);
    glLoadIdentity();
    glColor3f(0.6f, 0.6f, 0.6f);
    OpenGLApplyPackedRenderState(0x113);
    glBegin(7);
    glVertex3f(-100, 100, -10);
    glVertex3f(100, 100, -10);
    glVertex3f(100, -100, -10);
    glVertex3f(-100, -100, -10);
    glEnd();
    glColor4f(1, 1, 1, 1);
    glDisable(0xb90);
}
