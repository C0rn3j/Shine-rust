#include "ogl_renderer.h"

extern "C" {
__declspec(dllimport) long __stdcall ChangeDisplaySettingsA(void*, uint);
int g_nFullscreenSuspended;
extern void* g_pNvidia_var_agp_memory;
extern void* g_render_buffer_system_allocation;
extern int g_nNvidia_var_fence_count;
extern uint g_dwFirstNvidiaVarFence;
extern void (__stdcall *g_pfnActive_LogWglFreeMemoryNV)(void*);
extern void (__stdcall *g_pfnActive_LogGlDeleteFencesNV)(int, uint*);

void __cdecl FreeNvidiaRenderBuffers() {
    if (g_pNvidia_var_agp_memory && g_pfnActive_LogWglFreeMemoryNV) {
        g_pfnActive_LogWglFreeMemoryNV(g_pNvidia_var_agp_memory);
        g_pNvidia_var_agp_memory = 0;
    }
    if (g_render_buffer_system_allocation) {
        g_ppMemory_allocator->free_allocation(g_render_buffer_system_allocation);
        g_render_buffer_system_allocation = 0;
    }
    if (g_nNvidia_var_fence_count > 0) {
        g_pfnActive_LogGlDeleteFencesNV(1, &g_dwFirstNvidiaVarFence);
        g_nNvidia_var_fence_count = 0;
    }
}

void* __fastcall ReturnThisPointerStub2(void* self) {
    return self;
}
}

int OGLRenderer::HandleFullscreenActivationChange(int active) {
    if (!windows_gl_initialized) {
        g_nFullscreenSuspended = 0;
        return 0;
    }
    if (active) {
        if (fullscreen && g_nFullscreenSuspended) {
            g_nFullscreenSuspended = 0;
            ShutdownWindowsOpenGLRenderer(1);
            InitializeRendererWithDriverFallback("Hired Team");
        }
    } else if (fullscreen && !g_nFullscreenSuspended) {
        ChangeDisplaySettingsA(0, 0);
        g_nFullscreenSuspended = 1;
    }
    return 1;
}
