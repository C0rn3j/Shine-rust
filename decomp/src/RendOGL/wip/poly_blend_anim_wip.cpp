#include "ogl_shader_eval.h"
#include "ogl_effector.h"
#include "ogl_renderer.h"
#include "ogl_texture.h"

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
extern void* g_pCurrent_draw_entity;                           // 0x204bd5f4
extern OGLRenderer* g_pRenderer;                               // 0x2054286c
extern int g_render_batch_index_count;                         // 0x204ff4ac
extern int g_render_batch_vertex_count;                        // 0x204ff4b0
extern int g_render_buffer_vertex_limit;                       // 0x2054259c
extern int g_render_buffer_triangle_limit;                     // 0x205425a0
extern OGLEffector* g_pCurrent_batch_effector;                 // 0x204ff488
extern OGLEffectorLayer* g_pCurrent_batch_layers;              // 0x205427a8
extern int g_nCurrent_batch_fog_volume_index;                  // 0x204ff554
extern void* g_pBatch_vertex_buffer_base;                      // 0x204ff55c
extern OGLTextureInfo* g_apAnim_poly_blend_texture_buckets[128]; // 0x205425a4
extern int g_nAnim_poly_blend_rendered_count;                  // 0x203c073c
extern int g_nPoly_blend_verts_rendered_count;                 // 0x203c0740
extern int g_nPoly_blend_indices_rendered_count;               // 0x203c0744
void __cdecl BeginEffectorRenderBuffersWithLightmap(OGLEffector*, int);
}

struct OGLPolyBlendSelf {
    uchar pad_00[0x20];
    int orient_count;
    OGLSpriteOrientBasis* orients[16];

    int ComputeSpritePositionAndColor(void* entity, float* pos, float* color);
    void EmitSpriteQuadVertices(void* entity, float* pos, uint color, float* offset);
    void PrepareAnimatedBlendedPolygonRenderElement();
};

// 0x20030670: PrepareAnimatedBlendedPolygonRenderElement
void OGLPolyBlendSelf::PrepareAnimatedBlendedPolygonRenderElement() {
    void* entity = g_pCurrent_draw_entity;
    if (!entity) return;
    int prev_indices = g_render_batch_index_count;
    int prev_verts = g_render_batch_vertex_count;
    ++g_nAnim_poly_blend_rendered_count;
    float pos[3];
    float color[4];
    if (!ComputeSpritePositionAndColor(entity, pos, color)) return;
    OGLPackedColor rgba;
    rgba.b[0] = (uchar)(color[0] * 255.0f);
    rgba.b[1] = (uchar)(color[1] * 255.0f);
    rgba.b[2] = (uchar)(color[2] * 255.0f);
    rgba.b[3] = (uchar)(color[3] * 255.0f);
    uint packed = rgba.u32;

    if (g_render_batch_vertex_count == 0) {
        memset(g_apAnim_poly_blend_texture_buckets, 0, sizeof(g_apAnim_poly_blend_texture_buckets));
    }

    for (int i = 0; i < orient_count; ++i) {
        if (g_render_batch_vertex_count + 4 >= g_render_buffer_vertex_limit ||
            g_render_batch_index_count + 6 >= g_render_buffer_triangle_limit * 3) {
            g_pRenderer->EndEffectorRenderBuffers();
            if (g_render_buffer_vertex_limit <= 4) {
                g_pEngine_import->methods->fatal(g_pEngine_import,
                    "gfRB_CheckOverflow: numVerts > MAX (%d > %d)\n",
                    4, g_render_buffer_vertex_limit);
            }
            if (g_render_buffer_triangle_limit * 3 <= 6) {
                g_pEngine_import->methods->fatal(g_pEngine_import,
                    "gfRB_CheckOverflow: numIndices > MAX (%d > %d)\n",
                    6, g_render_buffer_triangle_limit * 3);
            }
            BeginEffectorRenderBuffersWithLightmap(g_pCurrent_batch_effector,
                                                   g_nCurrent_batch_fog_volume_index);
        }
        EmitSpriteQuadVertices(entity, pos, packed, orients[i]->offset);
        int base_vert = g_render_batch_vertex_count;
        for (int layer_idx = 0; layer_idx < g_pCurrent_batch_effector->layers.count; ++layer_idx) {
            OGLEffectorLayer* layer = &g_pCurrent_batch_layers[layer_idx];
            for (int tex_idx = 0; tex_idx < layer->texture_layers.count; ++tex_idx) {
                OGLTextureLayer* tl = layer->texture_layers.data[tex_idx];
                if (tl->current_texture || tl->animation) {
                    tl->UpdateTextureLayerAnimatedFrame((OGLSceneRenderEntry*)g_pCurrent_draw_entity, i << 1);
                    OGLTextureInfo* tex = tl->current_texture;
                    if (tex) {
                        OGLTextureInfo** bucket = &g_apAnim_poly_blend_texture_buckets[layer_idx * 32];
                        for (int b = 0; b < 32; ++b) {
                            if (!bucket[b]) {
                                g_apAnim_poly_blend_texture_buckets[layer_idx * 32 + b] = tex;
                                int* rec = (int*)((uchar*)g_pBatch_vertex_buffer_base + base_vert * 16);
                                tl->current_texture->batch_list_head = rec;
                                rec[3] = 4;
                                rec[11] = 6;
                                rec[7] = g_render_batch_index_count;
                                rec[15] = 0;
                                tl->current_texture->batch_list_tail = rec + 12;
                                break;
                            }
                            if (bucket[b] == tex) {
                                int* rec = (int*)((uchar*)g_pBatch_vertex_buffer_base + base_vert * 16);
                                *((int*)tex->batch_list_tail + 3) = base_vert;
                                rec[3] = 4;
                                rec[11] = 6;
                                rec[7] = g_render_batch_index_count;
                                rec[15] = 0;
                                tl->current_texture->batch_list_tail = rec + 12;
                                break;
                            }
                        }
                    }
                }
            }
        }
        g_render_batch_vertex_count += 4;
        g_render_batch_index_count += 6;
    }
    g_nPoly_blend_verts_rendered_count += g_render_batch_vertex_count - prev_verts;
    g_nPoly_blend_indices_rendered_count += g_render_batch_index_count - prev_indices;
}
