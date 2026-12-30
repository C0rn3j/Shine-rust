#include "ogl_texture.h"
#include "ogl_shader_eval.h"
#include "ogl_fan.h"

static inline uint PackQuadColor(float* rgba) {
    OGLPackedColor color;
    color.b[0] = (uchar)(rgba[0] * 255);
    color.b[1] = (uchar)(rgba[1] * 255);
    color.b[2] = (uchar)(rgba[2] * 255);
    color.b[3] = (uchar)(rgba[3] * 255);
    return color.u32;
}

int OGLRendererBase::QueueEffectQuad(OGLEffector* effect, int x, int y, int width, int height,
                                     float* rgba) {
    try {
        if (!effect) {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "CRender3D::mfDrawEf: NULL effector\n");
            return 0;
        }
        uint color = PackQuadColor(rgba);
        OGLFanInputVertex2D v[4];
        v[0].x = (float)x;
        v[0].y = (float)y;
        v[0].rgba = color;
        v[0].u = 0;
        v[0].v = 0;
        v[1].x = (float)(x + width);
        v[1].y = (float)y;
        v[1].rgba = color;
        v[1].u = 1;
        v[1].v = 0;
        v[2].x = (float)(x + width);
        v[2].y = (float)(y + height);
        v[2].rgba = color;
        v[2].u = 1;
        v[2].v = 1;
        v[3].x = (float)x;
        v[3].y = (float)(y + height);
        v[3].rgba = color;
        v[3].u = 0;
        v[3].v = 1;
        QueueTriangleFanFromVertices(effect->index, 4, v);
        return 1;
    } OGL_CATCH("CRender3D::mfDrawEf")
}

int OGLRendererBase::QueuePartialEffectQuad(OGLEffector* effect, OGLRectXYWH* dest,
        OGLRectXYWH* source, float* rgba, float scale_u, float scale_v) {
    try {
        if (!effect) {
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "CRender3D::mfDrawPartialEf: NULL effector\n");
            return 0;
        }
        uint color = PackQuadColor(rgba);
        float u0, v0, u1, v1;
        if (!scale_u) {
            int i, j = -1;
            int count = effect->layers.count;
            for (i = 0; i < count; ++i) {
                OGLEffectorLayer& layer = effect->layers[i];
                for (j = 0; j < layer.texture_layers.count; ++j) {
                    OGLTextureLayer* map = layer.texture_layers[j];
                    if (effect->render_flags & 0x40) {
                        if (map->texgen[3]) goto found;
                    } else if (map->current_texture || (map->animation && !map->texgen[2])) goto found;
                }
            }
        found:
            OGLTextureInfo* texture = 0;
            if (i != count && j != effect->layers[i].texture_layers.count) {
                OGLTextureLayer* map = effect->layers[i].texture_layers[j];
                texture = map->current_texture;
                if (!texture && map->animation) texture = map->animation->first_texture;
            }
            if (!texture && effect->layers[0].texture_layers.count)
                texture = effect->layers[0].texture_layers[0]->current_texture;
            int width = texture ? texture->source_width : 64;
            int height = texture ? texture->source_height : 64;
            if (source->width < 0) source->width = width;
            if (source->height < 0) source->height = height;
            u0 = (float)source->x / width;
            v0 = (float)source->y / height;
            u1 = (float)(source->x + source->width) / width;
            v1 = (float)(source->y + source->height) / height;
        } else {
            if (source->width < 0) source->width = (int)(1.0 / scale_u);
            if (source->height < 0) source->height = (int)(1.0 / scale_v);
            u0 = source->x * scale_u;
            v0 = source->y * scale_v;
            u1 = (source->x + source->width) * scale_u;
            v1 = (source->y + source->height) * scale_v;
        }
        float x = (float)dest->x, y = (float)dest->y;
        float width = (float)dest->width, height = (float)dest->height;
        OGLFanInputVertex2D v[4];
        v[0].x = x;
        v[0].y = y;
        v[0].rgba = color;
        v[0].u = u0;
        v[0].v = v0;
        v[1].x = x + width;
        v[1].y = y;
        v[1].rgba = color;
        v[1].u = u1;
        v[1].v = v0;
        v[2].x = x + width;
        v[2].y = y + height;
        v[2].rgba = color;
        v[2].u = u1;
        v[2].v = v1;
        v[3].x = x;
        v[3].y = y + height;
        v[3].rgba = color;
        v[3].u = u0;
        v[3].v = v1;
        QueueTriangleFanFromVertices(effect->index, 4, v);
        return 1;
    } OGL_CATCH("CRender3D::mfDrawPartialEf")
}
