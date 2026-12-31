#include "ogl_calls.h"
#include "ogl_texture.h"

struct OGLVarFenceSlot {
    uint fence;
    void* buffer;
};

extern "C" {
extern int g_render_buffer_vertex_limit;          // 0x2054259c
extern int g_render_buffer_triangle_limit;        // 0x205425a0
extern int g_nVar_fence_count;                    // 0x204ff4bc
extern uint g_uNvidia_var_agp_size;               // 0x20552a4c
extern void* g_pNvidia_var_agp_memory;            // 0x20552a54
extern OGLVarFenceSlot g_aVar_fences[17];         // 0x204ff4c8 (slot 1 at 0x204ff4d0)
extern void* g_render_buffer_system_allocation;   // 0x204ff3e8
extern void* g_pBatch_vertex_buffer;              // 0x204ff4a0
extern void* g_pBatch_vertex_buffer_base;         // 0x204ff55c
extern void* g_pDefault_var_vertex_buffer;        // 0x204ff4cc
extern float* g_pBatch_vertex_fog_factors;        // 0x204ff588
extern float* g_batch_separate_uv_array;          // 0x204ff580
extern float* g_batch_separate_lightmap_uv_array; // 0x204ff584
extern uint* g_batch_separate_color_array;        // 0x204ff58c
extern uint* g_render_batch_indices;              // 0x204ff4a8
extern void* g_apBump_tangent_light_vecs[4];      // 0x204ff560
extern void* g_apBump_tangent_half_vecs[4];       // 0x204ff570
void* __cdecl memset(void*, int, size_t);
#pragma intrinsic(memset)
}

#define ALIGN_ASSIGN(dst, p, T) \
    if (!((uint)(p) & 0x1f)) (dst) = (T)(p); \
    else (dst) = (T)(((uint)(p) + 0x20) & ~0x1fu)

extern "C" int __fastcall AllocateNvidiaRenderBuffers(OGLRenderer* pRenderer) {
    g_pEngine_import->methods->log(g_pEngine_import, 4,
        "\nAllocate render buffer for NVidia cards (%d verts, %d tris)...\n",
        g_render_buffer_vertex_limit, g_render_buffer_triangle_limit);

    int agp_size = 0;
    if (g_nVar_fence_count > 0) {
        agp_size = (g_render_buffer_vertex_limit * 0x28 + 0x20) * g_nVar_fence_count;
    }
    uint sys_size = g_render_buffer_vertex_limit * 0x50 + 0xe0 + g_render_buffer_triangle_limit * 0xc;
    if (pRenderer->feature_flags & 2) {
        sys_size += (g_render_buffer_vertex_limit + 2) * 0x80;
    }

    int stride = agp_size / g_nVar_fence_count;
    for (g_uNvidia_var_agp_size = agp_size; g_nVar_fence_count > 2; g_nVar_fence_count -= 2) {
        g_pEngine_import->methods->log(g_pEngine_import, 4,
            "  Allocating %f kbytes of fast AGP memory for NVidia cards (%d fences)...",
            (double)(agp_size * 0.001f), g_nVar_fence_count);
        g_pNvidia_var_agp_memory =
            ((void* (__stdcall *)(uint, float, float, float))g_pfnActive_LogWglAllocateMemoryNV)(
                agp_size, 0.0f, 0.0f, 0.5f);
        if (g_pNvidia_var_agp_memory) break;
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Failed\n");
        g_uNvidia_var_agp_size -= 2 * stride;
        agp_size = g_uNvidia_var_agp_size;
    }

    if (!g_pNvidia_var_agp_memory) {
        g_pEngine_import->methods->log(g_pEngine_import, 4, "Failed\n");
        g_nVar_fence_count = 0;
        return 0;
    }

    g_pEngine_import->methods->log(g_pEngine_import, 4, "Ok\n");
    ((void (__stdcall *)(uint, void*))g_pfnActive_LogGlVertexArrayRangeNV)(
        g_uNvidia_var_agp_size, g_pNvidia_var_agp_memory);
    glDisableClientState(0x851d);
    uchar* ptr = (uchar*)g_pNvidia_var_agp_memory;
    memset(ptr, 0, agp_size);

    for (int i = 0; i < g_nVar_fence_count; ++i) {
        void* aligned;
        ALIGN_ASSIGN(aligned, ptr, void*);
        g_aVar_fences[i + 1].buffer = aligned;
        ptr += g_render_buffer_vertex_limit * 0x28 + 0x20;
        ((void (__stdcall *)(int, uint*))g_pfnActive_LogGlGenFencesNV)(1, &g_aVar_fences[i + 1].fence);
    }

    uchar* sys = AllocateTextureBytes(sys_size);
    g_render_buffer_system_allocation = sys;
    if (!sys) {
        g_pEngine_import->methods->fatal(g_pEngine_import, "Can't allocate buffers for RB");
    }
    memset(sys, 0, sys_size);

    ALIGN_ASSIGN(g_pBatch_vertex_buffer, sys, void*);
    g_pDefault_var_vertex_buffer = g_pBatch_vertex_buffer;
    ALIGN_ASSIGN(g_pBatch_vertex_buffer_base, sys, void*);

    uchar* cur = sys + (g_render_buffer_vertex_limit + 2) * 16;
    ALIGN_ASSIGN(g_pBatch_vertex_fog_factors, cur, float*);
    cur += g_render_buffer_vertex_limit * 4 + 32;
    ALIGN_ASSIGN(g_batch_separate_uv_array, cur, float*);
    cur += g_render_buffer_vertex_limit * 8 + 32;
    ALIGN_ASSIGN(g_batch_separate_lightmap_uv_array, cur, float*);
    cur += g_render_buffer_vertex_limit * 8 + 32;
    ALIGN_ASSIGN(g_batch_separate_color_array, cur, uint*);
    cur += g_render_buffer_vertex_limit * 4 + 32;
    ALIGN_ASSIGN(g_render_batch_indices, cur, uint*);
    cur += g_render_buffer_triangle_limit * 12 + 32;

    if (pRenderer->feature_flags & 2) {
        void** half = g_apBump_tangent_half_vecs;
        for (int i = 0; i < 4; ++i) {
            if (!((uint)cur & 0x1f)) g_apBump_tangent_light_vecs[i] = cur;
            else g_apBump_tangent_light_vecs[i] = (void*)(((uint)cur + 0x20) & ~0x1fu);
            cur += (g_render_buffer_vertex_limit + 2) * 16;
            if (!((uint)cur & 0x1f)) g_apBump_tangent_half_vecs[i] = cur;
            else g_apBump_tangent_half_vecs[i] = (void*)(((uint)cur + 0x20) & ~0x1fu);
            cur += (g_render_buffer_vertex_limit + 2) * 16;
        }
    }
    return 1;
}
