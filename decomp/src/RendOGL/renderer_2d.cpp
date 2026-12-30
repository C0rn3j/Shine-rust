#include "ogl_texture.h"
#include "ogl_bind.h"

extern "C" int g_nGl_cull_face_mode;

void OGLRenderer::SetOrthographic2DViewport(int width, int height) {
    if (width <= 0) width = video_width;
    if (height <= 0) height = video_height;
    glViewport(0, 0, width, height);
    glScissor(0, 0, width, height);
    glMatrixMode(0x1701);
    glLoadIdentity();
    glOrtho(0, width, height, 0, -99999, 99999);
    glMatrixMode(0x1700);
    glLoadIdentity();
    OpenGLApplyPackedRenderState(0x10065);
    if (g_nGl_cull_face_mode != 2) {
        glDisable(0xb44);
        g_nGl_cull_face_mode = 2;
    }
    glDisable(0x3000);
    glDepthRange(0, 0);
    glColor4f(1, 1, 1, 1);
}

static inline void DrawQuad(int x, int y, int width, int height) {
    glBegin(7);
    glTexCoord2i(0, 0);
    glVertex2i(x, y);
    glTexCoord2i(1, 0);
    glVertex2i(x + width, y);
    glTexCoord2i(1, 1);
    glVertex2i(x + width, y + height);
    glTexCoord2i(0, 1);
    glVertex2i(x, y + height);
    glEnd();
}

int OGLRenderer::DrawTextureQuad2D(OGLTextureInfo* texture, int x, int y, int width, int height, uint flags) {
    try {
        OpenGLApplyPackedRenderState((flags & 1) ? 0x10065 : flags | 0x10000);
        BindGlobalTexture2DCached(texture->texture_handle);
        DrawQuad(x, y, width, height);
        BindGlobalTexture2DCached(0);
        return 1;
    } OGL_CATCH("CRender3DOpenGL::mfDrawPicForTex")
}

uint OGLRenderer::DrawBoundTextureQuad2D(int x, int y, int width, int height, uint flags) {
    try {
        OpenGLApplyPackedRenderState((flags & 1) ? 0x10065 : flags | 0x10000);
        DrawQuad(x, y, width, height);
        BindGlobalTexture2DCached(0);
        return 1;
    } OGL_CATCH("CRender3DOpenGL::mfDrawPicForTex")
}

int OGLRenderer::DrawTextureSubrect2D(OGLTextureInfo* texture, OGLRectXYWH* screen,
                                      OGLRectXYWH* source, float* color, uint flags) {
    try {
        BindTexture2DImpl(this, texture->texture_handle);
        float s0 = (float)source->x / texture->source_width;
        float t0 = (float)source->y / texture->source_height;
        if (source->width < 0) source->width = texture->source_width;
        if (source->height < 0) source->height = texture->source_height;
        float s1 = (float)(source->x + source->width) / texture->source_width;
        float t1 = (float)(source->y + source->height) / texture->source_height;
        uint state = 0x10000;
        if (flags <= 3) {
            if (flags & 1) state = 0x10065;
            if (flags & 2) glColor4fv(color);
            else glColor4f(1, 1, 1, 1);
        } else {
            glColor4fv(color);
            state = flags;
        }
        OpenGLApplyPackedRenderState(state);
        glBegin(7);
        glTexCoord2f(s0, t0);
        glVertex2i(screen->x, screen->y);
        glTexCoord2f(s1, t0);
        glVertex2i(screen->x + screen->width, screen->y);
        glTexCoord2f(s1, t1);
        glVertex2i(screen->x + screen->width, screen->y + screen->height);
        glTexCoord2f(s0, t1);
        glVertex2i(screen->x, screen->y + screen->height);
        glEnd();
        BindTexture2DImpl(this, 0);
        if (flags & 2) glColor4f(1, 1, 1, 1);
        return 1;
    } OGL_CATCH("CRender3DOpenGL::mfDrawPartialPicForTex")
}

int OGLRenderer::ReadTextureImageAndMetadata(int index, void** pixels, int* width,
                                             int* height, uint* handle) {
    OGLTextureInfo* texture = g_ppTexture_registry_items[index];
    try {
        if (!glGetTexImage) return 0;
        if (pixels) {
            uchar* data = AllocateTextureBytes(texture->width * texture->height * 4);
            BindTexture2DImpl(this, texture->texture_handle);
            glGetTexImage(0xde1, 0, 0x1908, 0x1401, data);
            *pixels = data;
        }
        if (width) *width = texture->width;
        if (height) *height = texture->height;
        if (handle) *handle = texture->texture_handle;
        return 1;
    } OGL_CATCH("CRender3DOpenGL::mfGetPicForNum")
}
