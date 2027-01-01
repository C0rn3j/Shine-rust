#include "ogl_calls.h"
#include "ogl_timer.h"

struct OGLShadowVertexEdge {
    int target_vertex;
    int face_lit;
};

extern "C" {
extern uint g_dwStencil_shadow_probe_flags;
extern float g_flStencil_shadow_probe_start_time;
extern int g_render_batch_vertex_count;
extern void* g_pBatch_vertex_buffer;
extern void* g_pBatch_vertex_buffer_base;
extern int g_batch_vertex_stride;
extern int g_anShadow_vertex_adj_counts[1024];
extern OGLShadowVertexEdge g_aShadow_vertex_adj[1024][32];

// 0x200760e0: DrawStencilShadowSilhouetteQuads
void __cdecl DrawStencilShadowSilhouetteQuads() {
    int counters[2]; // emitted strips, shared edges
    counters[1] = 0;
    counters[0] = 0;
    int probe_armed = g_dwStencil_shadow_probe_flags & 1;
    uchar* vertex = (uchar*)g_pBatch_vertex_buffer;
    for (int i = 0; i < g_render_batch_vertex_count; i++, vertex += g_batch_vertex_stride) {
        for (int j = 0; j < g_anShadow_vertex_adj_counts[i]; j++) {
            if (!g_aShadow_vertex_adj[i][j].face_lit)
                continue;
            int target = g_aShadow_vertex_adj[i][j].target_vertex;
            int reverse_count = g_anShadow_vertex_adj_counts[target];
            int lit_counts[2];
            lit_counts[1] = 0;
            lit_counts[0] = 0;
            for (int k = 0; k < reverse_count; ++k) {
                if (g_aShadow_vertex_adj[target][k].target_vertex == i)
                    lit_counts[g_aShadow_vertex_adj[target][k].face_lit]++;
            }
            if (!lit_counts[1]) {
                glBegin(5);
                glVertex3fv((float*)vertex);
                glVertex3fv((float*)((uchar*)g_pBatch_vertex_buffer_base + i * 16));
                glVertex3fv((float*)((uchar*)g_pBatch_vertex_buffer + target * g_batch_vertex_stride));
                glVertex3fv((float*)((uchar*)g_pBatch_vertex_buffer_base + target * 16));
                glEnd();
                counters[0]++;
            } else {
                counters[1]++;
            }
        }
        if (counters[0] > 4 && probe_armed) {
            uint lo, hi;
            SHINE_READ_COUNTER(lo, hi);
            g_flStencil_shadow_probe_start_time = (float)((hi * 4294967296.0 + lo) * g_dblSeconds_per_cpu_cycle);
            g_dwStencil_shadow_probe_flags |= 2;
            return;
        }
    }
}
}
