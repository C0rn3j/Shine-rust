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
    int probe_armed = g_dwStencil_shadow_probe_flags & 1;
    int shared = 0;
    int emitted = 0;
    for (int i = 0; i < g_render_batch_vertex_count; i++) {
        int count = g_anShadow_vertex_adj_counts[i];
        OGLShadowVertexEdge* edge = g_aShadow_vertex_adj[i];
        for (int j = 0; j < count; j++, edge++) {
            if (!edge->face_lit)
                continue;
            int target = edge->target_vertex;
            int lit_counts[2];
            lit_counts[0] = 0;
            lit_counts[1] = 0;
            int tcount = g_anShadow_vertex_adj_counts[target];
            OGLShadowVertexEdge* tedge = g_aShadow_vertex_adj[target];
            for (int k = 0; k < tcount; k++, tedge++) {
                if (tedge->target_vertex == i)
                    lit_counts[tedge->face_lit]++;
            }
            if (lit_counts[1]) {
                shared++;
                continue;
            }
            glBegin(5);
            glVertex3fv((float*)((uchar*)g_pBatch_vertex_buffer + i * g_batch_vertex_stride));
            glVertex3fv((float*)((uchar*)g_pBatch_vertex_buffer_base + i * 16));
            glVertex3fv((float*)((uchar*)g_pBatch_vertex_buffer + target * g_batch_vertex_stride));
            glVertex3fv((float*)((uchar*)g_pBatch_vertex_buffer_base + target * 16));
            glEnd();
            emitted++;
        }
        if (emitted > 4 && probe_armed) {
            uint lo, hi;
            SHINE_READ_COUNTER(lo, hi);
            g_flStencil_shadow_probe_start_time = (float)((hi * 4294967296.0 + lo) * g_dblSeconds_per_cpu_cycle);
            g_dwStencil_shadow_probe_flags |= 2;
            return;
        }
    }
}
}
