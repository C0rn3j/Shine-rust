#include "ogl_shader_eval.h"
#include "ogl_effector.h"
#include "ogl_renderer.h"

extern "C" {
extern void* g_pCurrent_draw_entity;
extern OGLRenderer* g_pRenderer;
extern int g_render_batch_index_count;
extern int g_render_batch_vertex_count;
extern int g_render_buffer_vertex_limit;
extern int g_render_buffer_triangle_limit;
extern OGLEffector* g_pCurrent_batch_effector;
extern int g_nCurrent_batch_fog_volume_index;
extern int g_nPoly_blend_rendered_count;
extern int g_nPoly_blend_verts_rendered_count;
extern int g_nPoly_blend_indices_rendered_count;
void __cdecl BeginEffectorRenderBuffersWithLightmap(OGLEffector*, int);
}

// Inlining this first read preserves the index-first reloads around the loop.
static inline int BatchVertexCount() {
    return g_render_batch_vertex_count;
}

struct OGLPolyBlendSelf {
    uchar pad_00[0x20];
    int orient_count;
    OGLSpriteOrientBasis* orients[16];

    int ComputeSpritePositionAndColor(void* entity, float* pos, float* color);
    void EmitSpriteQuadVertices(void* entity, float* pos, uint color, float* offset);
    void PrepareBlendedPolygonRenderElement();
};

// 0x20030380: PrepareBlendedPolygonRenderElement
void OGLPolyBlendSelf::PrepareBlendedPolygonRenderElement() {
    void* entity = g_pCurrent_draw_entity;
    if (!entity) return;
    int prev_verts = BatchVertexCount();
    int prev_indices = g_render_batch_index_count;
    ++g_nPoly_blend_rendered_count;
    float pos[3];
    float color[4];
    if (!ComputeSpritePositionAndColor(entity, pos, color)) return;
    uchar rgba[4];
    rgba[0] = (uchar)(color[0] * 255.0f);
    rgba[1] = (uchar)(color[1] * 255.0f);
    rgba[2] = (uchar)(color[2] * 255.0f);
    rgba[3] = (uchar)(color[3] * 255.0f);
    uint packed = *(uint*)rgba;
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
        g_render_batch_vertex_count += 4;
        g_render_batch_index_count += 6;
    }
    g_nPoly_blend_verts_rendered_count += g_render_batch_vertex_count - prev_verts;
    g_nPoly_blend_indices_rendered_count += g_render_batch_index_count - prev_indices;
}
