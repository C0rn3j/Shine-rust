#include "ogl_surface_elements.h"
#include "ogl_view.h"
#include "ogl_cvars.h"
#include "ogl_scene_counters.h"
#include "ogl_renderer.h"

extern "C" {
extern uint g_dwActive_dlight_mask;            // 0x204ff490
extern int g_render_batch_vertex_count;        // 0x204ff4b0
extern int g_render_batch_index_count;         // 0x204ff4ac
extern int g_render_buffer_vertex_limit;       // 0x2054259c
extern int g_render_buffer_triangle_limit;     // 0x205425a0
extern uint* g_render_batch_indices;           // 0x204ff4a8
extern OGLRenderer* g_pRenderer;               // 0x2054286c
extern OGLEffector* g_pCurrent_batch_effector; // 0x204ff488
extern int g_nCurrent_batch_fog_volume_index;  // 0x204ff554
void __cdecl BeginEffectorRenderBuffersWithLightmap(OGLEffector* effector, int fog_idx);
}

struct OGLCurveRenderSelf : OGLCurveRenderElement {
    void EmitIndexedCurveGridVertices(int row_start, int* row_indices, int* col_indices,
                                      int num_rows, int num_cols);
};

// 0x2002b380: RenderCurvePatchElement
extern "C" void __fastcall RenderCurvePatchElement(OGLCurveRenderElement* pCurve) {
    ++DAT_203c06e0[1];
    g_dwActive_dlight_mask |= pCurve->curve_light_mask;

    float cx = pCurve->center_copy[0];
    float cy = pCurve->center_copy[1];
    float cz = pCurve->center_copy[2];
    float delta[3];
    delta[0] = g_OGLObjectTransformState.aBasis[0] * cx +
               g_OGLObjectTransformState.aBasis[3] * cy +
               g_OGLObjectTransformState.aBasis[6] * cz +
               g_OGLObjectTransformState.aOrigin[0] - g_OGLViewState.aOrigin[0];
    delta[1] = g_OGLObjectTransformState.aBasis[1] * cx +
               g_OGLObjectTransformState.aBasis[4] * cy +
               g_OGLObjectTransformState.aBasis[7] * cz +
               g_OGLObjectTransformState.aOrigin[1] - g_OGLViewState.aOrigin[1];
    delta[2] = g_OGLObjectTransformState.aBasis[2] * cx +
               g_OGLObjectTransformState.aBasis[5] * cy +
               g_OGLObjectTransformState.aBasis[8] * cz +
               g_OGLObjectTransformState.aOrigin[2] - g_OGLViewState.aOrigin[2];
    float depth = delta[0] * g_OGLViewState.aForward[0] +
                  delta[1] * g_OGLViewState.aForward[1] +
                  delta[2] * g_OGLViewState.aForward[2];
    if (depth < 0.0f) depth = -depth;
    depth -= pCurve->radius_copy;
    if (depth < 1.0f) depth = 1.0f;

    float max_err = g_cvar_r_CurveLodBias.numeric_value / depth;
    int col_indices[65];
    int row_indices[65];

    int num_cols = 1;
    col_indices[0] = 0;
    for (int i = 1; i < pCurve->grid_size[0] - 1; ++i) {
        if (pCurve->lod_errors[0][i] <= max_err) {
            col_indices[num_cols++] = i;
        }
    }
    col_indices[num_cols++] = pCurve->grid_size[0] - 1;

    int num_rows = 1;
    row_indices[0] = 0;
    for (int j = 1; j < pCurve->grid_size[1] - 1; ++j) {
        if (pCurve->lod_errors[1][j] <= max_err) {
            row_indices[num_rows++] = j;
        }
    }
    row_indices[num_rows++] = pCurve->grid_size[1] - 1;

    int prev_verts = g_render_batch_vertex_count;
    int prev_indices = g_render_batch_index_count;
    int row = 0;
    while (row < num_rows - 1) {
        int base_vert = g_render_batch_vertex_count;
        int max_rows_v = (g_render_buffer_vertex_limit - base_vert) / num_cols;
        int chunk_rows = (g_render_buffer_triangle_limit * 3 - g_render_batch_index_count) / (num_cols * 6);
        if (max_rows_v < 2 || chunk_rows < 1) {
            g_pRenderer->EndEffectorRenderBuffers();
            BeginEffectorRenderBuffersWithLightmap(g_pCurrent_batch_effector,
                                                   g_nCurrent_batch_fog_volume_index);
            continue;
        }
        if (max_rows_v < chunk_rows + 1) chunk_rows = max_rows_v - 1;
        if (row + chunk_rows > num_rows) chunk_rows = num_rows - row;

        ((OGLCurveRenderSelf*)pCurve)->EmitIndexedCurveGridVertices(
            row, row_indices, col_indices, chunk_rows, num_cols);

        int count = g_render_batch_index_count;
        uint* out = g_render_batch_indices + count;
        for (int r = chunk_rows - 1; r--; ) {
            base_vert += num_cols;
            int cur = base_vert;
            int prev = base_vert - num_cols + 1;
            count += (num_cols - 1) * 6;
            for (int c = num_cols - 1; c--; ) {
                out[0] = prev - 1;
                out[1] = cur;
                out[2] = prev;
                out[3] = prev;
                out[4] = cur;
                out[5] = ++cur;
                out += 6;
                ++prev;
            }
        }
        g_render_batch_index_count = count;
        g_render_batch_vertex_count += chunk_rows * num_cols;
        row += chunk_rows - 1;
    }

    DAT_203c06e0[2] += g_render_batch_vertex_count - prev_verts;
    DAT_203c06e0[3] += g_render_batch_index_count - prev_indices;
}
