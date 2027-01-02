#include "ogl_renderer.h"
#include "ogl_calls.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
}

// 0x20045880: shared by both renderer vtables at slot +0x0c.
int OGLRendererBase::DrawScaledFontGlyph(int ch, int x, int y, float* color, float sx, float sy) {
    OGLStartupFont* font = &fonts[selected_font_index];
    int idx = ch - 0x21;
    if (idx < 0) {
        idx = 0;
    } else if (idx >= font->metric_count) {
        idx = 0;
    }
    OGLStartupFont::Metric* m = &font->metrics[idx];
    OGLRectXYWH src, dst;
    dst.y = y;
    dst.width = src.width = m->width;
    src.height = m->height;
    dst.x = x;
    dst.height = src.height;
    if (sx != 1.0f) {
        dst.width = (int)(src.width * sx);
    }
    if (sy != 1.0f) {
        dst.height = (int)(src.height * sy);
    }
    src.y = m->y;
    int u = m->x;
    OGLEffector* material = font->material;
    src.x = u;
    g_pRenderer->QueuePartialEffectQuad(material, &dst, &src,
                                        color, font->texel_scale_x, font->texel_scale_y);
    if (sx != 1.0f) {
        return (int)(m->width * sx);
    }
    return m->width;
}
