#include "ogl_calls.h"
#include "ogl_texture.h"
#include "ogl_cvars.h"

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
extern float* g_pBatch_vertex_fog_factors;        // 0x204ff588
extern float* g_batch_separate_uv_array;          // 0x204ff580
extern float* g_batch_separate_lightmap_uv_array; // 0x204ff584
extern uint* g_batch_separate_color_array;        // 0x204ff58c
extern uint* g_render_batch_indices;              // 0x204ff4a8
extern void* g_bump_tangent_vectors[8];      // 0x204ff560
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

    ALIGN_ASSIGN(g_aVar_fences[0].buffer, sys, void*);
    g_pBatch_vertex_buffer = g_aVar_fences[0].buffer;
    ALIGN_ASSIGN(g_pBatch_vertex_buffer_base, sys, void*);

    int count = g_render_buffer_vertex_limit;
    uchar* cur = sys + (count + 2) * 16;
    ALIGN_ASSIGN(g_pBatch_vertex_fog_factors, cur, float*);
    cur += count * 4 + 32;
    ALIGN_ASSIGN(g_batch_separate_uv_array, cur, float*);
    cur += count * 8 + 32;
    ALIGN_ASSIGN(g_batch_separate_lightmap_uv_array, cur, float*);
    cur += count * 8 + 32;
    ALIGN_ASSIGN(g_batch_separate_color_array, cur, uint*);
    cur += count * 4 + 32;
    ALIGN_ASSIGN(g_render_batch_indices, cur, uint*);
    cur += g_render_buffer_triangle_limit * 12 + 32;

    if (pRenderer->feature_flags & 2) {
        // The first four pointers hold light vectors, the next four half vectors.
        // Preserve the DLL's independent limit loads after each pointer store.
        const volatile int& limit = g_render_buffer_vertex_limit;
        for (void** half = g_bump_tangent_vectors + 4;
             (int)half < (int)(g_bump_tangent_vectors + 8); ++half) {
            void* aligned;
            ALIGN_ASSIGN(aligned, cur, void*);
            half[-4] = aligned;
            cur += (limit + 2) * 16;
            ALIGN_ASSIGN(aligned, cur, void*);
            *half = aligned;
            cur += (limit + 2) * 16;
        }
    }
    return 1;
}

extern "C" {
extern int g_nCurrent_var_fence_slot;
extern uint g_nTotal_var_fences_issued, g_render_key_queue_count;
extern float g_aWave_sin_table[1024], g_aWave_cos_table[1024], g_aWave_hill_table[1024];
extern float g_aWave_square_table[1024], g_aWave_triangle_table[1024];
extern float g_aWave_sawtooth_table[1024], g_aWave_inv_sawtooth_table[1024];
extern float g_aFog_table[256], g_aRandomSigned[256];
extern uchar g_aRandomByte[256];
extern void *g_shaderDispatch[35], *g_defaultShaderDispatch[35];
__declspec(dllimport) int __cdecl rand();
double __cdecl sin(double), __cdecl cos(double), __cdecl pow(double, double);
void* __cdecl memcpy(void*, const void*, size_t);
#pragma intrinsic(sin, cos, pow, memcpy)
}

void OGLRenderer::InitializeRenderBuffersAndLookupTables() {
    g_render_buffer_vertex_limit = g_cvar_gl_RB_Verts.integer_value;
    g_render_buffer_triangle_limit = g_cvar_gl_RB_Tris.integer_value;
    g_nCurrent_var_fence_slot = 0;
    g_nTotal_var_fences_issued = 0;
    int ready = 0;
    if (g_nVar_fence_count) ready = AllocateNvidiaRenderBuffers(this);
    if (!ready) {
        g_pEngine_import->methods->log(g_pEngine_import, 4,
            "\nAllocate render buffer in system memory (%d verts, %d tris)...\n",
            g_render_buffer_vertex_limit, g_render_buffer_triangle_limit);
        uint size = g_render_buffer_vertex_limit * 80 + 224 + g_render_buffer_triangle_limit * 12;
        if (feature_flags & 2) size += (g_render_buffer_vertex_limit + 2) * 128;
        uchar* cur = AllocateTextureBytes(size);
        g_render_buffer_system_allocation = cur;
        if (!cur) g_pEngine_import->methods->fatal(g_pEngine_import, "Can't allocate buffers for RB");
        memset(cur, 0, size);

        // Advance the unaligned cursor; only the published pointers are rounded.
        ALIGN_ASSIGN(g_pBatch_vertex_buffer, cur, void*);
        cur += g_render_buffer_vertex_limit * 40 + 32;
        ALIGN_ASSIGN(g_render_batch_indices, cur, uint*);
        cur += g_render_buffer_triangle_limit * 12 + 32;
        ALIGN_ASSIGN(g_pBatch_vertex_buffer_base, cur, void*);
        cur += (g_render_buffer_vertex_limit + 2) * 16;
        ALIGN_ASSIGN(g_batch_separate_color_array, cur, uint*);
        cur += g_render_buffer_vertex_limit * 4 + 32;
        ALIGN_ASSIGN(g_batch_separate_uv_array, cur, float*);
        cur += g_render_buffer_vertex_limit * 8 + 32;
        ALIGN_ASSIGN(g_batch_separate_lightmap_uv_array, cur, float*);
        cur += g_render_buffer_vertex_limit * 8 + 32;
        ALIGN_ASSIGN(g_pBatch_vertex_fog_factors, cur, float*);
        cur += g_render_buffer_vertex_limit * 4 + 32;
        if (feature_flags & 2) {
            const volatile int& limit = g_render_buffer_vertex_limit;
            for (void** half = g_bump_tangent_vectors + 4;
                 (int)half < (int)(g_bump_tangent_vectors + 8); ++half) {
                void* aligned;
                ALIGN_ASSIGN(aligned, cur, void*);
                half[-4] = aligned;
                cur += (limit + 2) * 16;
                ALIGN_ASSIGN(aligned, cur, void*);
                *half = aligned;
                cur += (limit + 2) * 16;
            }
        }
    }

    glEnableClientState(0x8074);
    for (int i = 0; i < 1024; ++i) {
        float x = (float)i;
        double phase = x * (6.283185307179586 / 1023);
        g_aWave_sin_table[i] = (float)sin(phase);
        g_aWave_cos_table[i] = (float)cos(phase);
        g_aWave_hill_table[i] = (float)sin(x * (3.141592653589793 / 1023));
        if (i < 512) g_aWave_square_table[i] = 1.0f;
        else g_aWave_square_table[i] = -1.0f;
        g_aWave_sawtooth_table[i] = x / 1024.0f;
        g_aWave_inv_sawtooth_table[i] = (float)(1.0 - g_aWave_sawtooth_table[i]);
        if (i < 512) {
            if (i < 256) g_aWave_triangle_table[i] = (float)(x / 256.0);
            else g_aWave_triangle_table[i] = (float)(1.0 - g_aWave_triangle_table[i - 256]);
        } else g_aWave_triangle_table[i] = (float)(1.0 - g_aWave_triangle_table[i - 512]);
    }
    for (i = 0; i < 256; ++i) {
        g_aRandomSigned[i] = (float)((float)(rand() * (1.0 / 32767)) * 2.0 - 1);
        g_aRandomByte[i] = (uchar)(rand() * (255.0 / 32767));
    }
    for (int j = 0; j < 256; ++j)
        g_aFog_table[j] = (float)pow(j * (1.0 / 255), 0.5);
    memcpy(g_shaderDispatch, g_defaultShaderDispatch, sizeof(g_shaderDispatch));
    g_render_key_queue_count = 0;
    memset(&batch_counters, 0, sizeof(batch_counters));
}
