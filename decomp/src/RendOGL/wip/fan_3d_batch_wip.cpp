#include "ogl_fan.h"
#include "ogl_renderer.h"

struct OGLEffector;

extern "C" {
extern int g_render_batch_vertex_count;        // 0x204ff4b0
extern int g_render_batch_index_count;         // 0x204ff4ac
extern int g_render_buffer_vertex_limit;       // 0x2054259c
extern int g_render_buffer_triangle_limit;     // 0x205425a0
extern OGLRenderer* g_pRenderer;               // 0x2054286c
extern OGLEffector* g_pCurrent_batch_effector; // 0x204ff488
extern int g_nCurrent_batch_fog_volume_index;  // 0x204ff554
extern uint* g_render_batch_indices;           // 0x204ff4a8
extern uint g_batch_vertex_format_flags;       // 0x204ff590
extern float* g_pBatch_vertex_write_ptr;       // 0x204ff4a4
extern uint* g_batch_separate_color_array;     // 0x204ff58c
extern float* g_batch_separate_uv_array;       // 0x204ff580
extern int g_nScript_color_bgr_swap;           // 0x204bd600
extern int g_batch_color_field_offset;         // 0x204ff49c
extern int g_batch_uv_field_offset;            // 0x204ff498
extern int g_batch_vertex_stride;              // 0x204ff494
extern int g_nNum_render_client_polys;         // 0x202146a4
extern int g_nNum_client_poly_verts;           // 0x202146a8
extern int g_nNum_client_poly_indices;         // 0x202146ac

void __cdecl BeginEffectorRenderBuffersWithLightmap(OGLEffector* effector, int fog_idx);
}

static inline uint MaybeSwapBgr(uint color) {
    if (g_nScript_color_bgr_swap) {
        uint r = color & 0xffu;
        uint b = (color >> 16) & 0xffu;
        color = (color & 0xff00ff00u) | (b | (r << 16));
    }
    return color;
}

void __fastcall AppendQueued3DFanToRenderBatch(OGLQueuedFan3D* pFan) {
    g_nNum_render_client_polys++;
    int prev_verts = g_render_batch_vertex_count;
    int prev_indices = g_render_batch_index_count;
    int num_verts = pFan->vertex_count;
    int num_indices = pFan->index_count;
    if (num_verts + g_render_batch_vertex_count >= g_render_buffer_vertex_limit ||
        num_indices + g_render_batch_index_count >= g_render_buffer_triangle_limit * 3) {
        g_pRenderer->EndEffectorRenderBuffers();
        if (num_verts >= g_render_buffer_vertex_limit) {
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "gfRB_CheckOverflow: numVerts > MAX (%d > %d)\n",
                num_verts, g_render_buffer_vertex_limit);
        }
        if (num_indices >= g_render_buffer_triangle_limit * 3) {
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "gfRB_CheckOverflow: numIndices > MAX (%d > %d)\n",
                num_indices, g_render_buffer_triangle_limit * 3);
        }
        BeginEffectorRenderBuffersWithLightmap(g_pCurrent_batch_effector,
                                               g_nCurrent_batch_fog_volume_index);
    }

    int base_vert = g_render_batch_vertex_count;
    uint* dst_idx = g_render_batch_indices + g_render_batch_index_count;
    int i;
    for (i = 0; i < pFan->index_count; i++) {
        *dst_idx++ = pFan->indices[i] + base_vert;
    }
    g_render_batch_index_count += i;

    OGLFanStoredVertex3D* src = pFan->vertices;
    float* dst = g_pBatch_vertex_write_ptr;
    switch (g_batch_vertex_format_flags & ~0x20u) {
    case 1: {
        uint* dst_col = g_batch_separate_color_array + base_vert;
        float* dst_uv = (float*)((uchar*)g_pBatch_vertex_write_ptr + g_batch_uv_field_offset);
        for (i = 0; i < pFan->vertex_count; i++, dst_col++) {
            dst[0] = src->x;
            dst[1] = src->y;
            dst[2] = src->z;
            dst_uv[0] = src->u;
            dst_uv[1] = src->v;
            *dst_col = src->rgba;
            dst = (float*)((uchar*)dst + g_batch_vertex_stride);
            dst_uv = (float*)((uchar*)dst_uv + g_batch_vertex_stride);
            src++;
        }
        break;
    }
    case 3: {
        uint* dst_col = (uint*)((uchar*)g_pBatch_vertex_write_ptr + g_batch_color_field_offset);
        float* dst_uv = (float*)((uchar*)g_pBatch_vertex_write_ptr + g_batch_uv_field_offset);
        for (i = 0; i < pFan->vertex_count; i++) {
            dst[0] = src->x;
            dst[1] = src->y;
            dst[2] = src->z;
            *dst_col = src->rgba;
            dst_uv[0] = src->u;
            dst_uv[1] = src->v;
            dst = (float*)((uchar*)dst + g_batch_vertex_stride);
            dst_uv = (float*)((uchar*)dst_uv + g_batch_vertex_stride);
            dst_col = (uint*)((uchar*)dst_col + g_batch_vertex_stride);
            src++;
        }
        break;
    }
    case 8: {
        uint* dst_col = g_batch_separate_color_array + base_vert;
        float* dst_uv = g_batch_separate_uv_array + base_vert * 2;
        for (i = 0; i < pFan->vertex_count; i++, dst_uv += 2, dst_col++) {
            dst[0] = src->x;
            dst[1] = src->y;
            dst[2] = src->z;
            dst_uv[0] = src->u;
            dst_uv[1] = src->v;
            *dst_col = src->rgba;
            dst = (float*)((uchar*)dst + g_batch_vertex_stride);
            src++;
        }
        break;
    }
    case 10: {
        uint* dst_col = (uint*)((uchar*)g_pBatch_vertex_write_ptr + g_batch_color_field_offset);
        float* dst_uv = g_batch_separate_uv_array + base_vert * 2;
        for (i = 0; i < pFan->vertex_count; i++, dst_uv += 2) {
            dst[0] = src->x;
            dst[1] = src->y;
            dst[2] = src->z;
            *dst_col = src->rgba;
            dst_uv[0] = src->u;
            dst_uv[1] = src->v;
            dst = (float*)((uchar*)dst + g_batch_vertex_stride);
            dst_col = (uint*)((uchar*)dst_col + g_batch_vertex_stride);
            src++;
        }
        break;
    }
    case 2: {
        uint* dst_col = (uint*)((uchar*)g_pBatch_vertex_write_ptr + g_batch_color_field_offset);
        for (i = 0; i < pFan->vertex_count; i++) {
            dst[0] = src->x;
            dst[1] = src->y;
            dst[2] = src->z;
            *dst_col = src->rgba;
            dst = (float*)((uchar*)dst + g_batch_vertex_stride);
            dst_col = (uint*)((uchar*)dst_col + g_batch_vertex_stride);
            src++;
        }
        break;
    }
    case 0:
        for (i = 0; i < pFan->vertex_count; i++) {
            dst[0] = src->x;
            dst[1] = src->y;
            dst[2] = src->z;
            dst = (float*)((uchar*)dst + g_batch_vertex_stride);
            src++;
        }
        break;
    }

    if ((g_batch_vertex_format_flags & 2) && g_nScript_color_bgr_swap) {
        uint* col = (uint*)((uchar*)g_pBatch_vertex_write_ptr + g_batch_color_field_offset);
        for (i = 0; i < pFan->vertex_count; i++, col = (uint*)((uchar*)col + g_batch_vertex_stride)) {
            *col = MaybeSwapBgr(*col);
        }
    }

    g_pBatch_vertex_write_ptr = dst;
    g_render_batch_vertex_count += pFan->vertex_count;
    g_nNum_client_poly_verts += g_render_batch_vertex_count - prev_verts;
    g_nNum_client_poly_indices += g_render_batch_index_count - prev_indices;
}
