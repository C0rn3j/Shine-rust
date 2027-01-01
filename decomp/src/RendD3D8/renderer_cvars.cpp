#include "ogl_cvars.h"
#include "ogl_runtime.h"

extern "C" void __cdecl VisitRendererVariablesWithEngineCallback();

struct D3D8Renderer {
    void RegisterD3D8Cvars();
    void VisitRendererConfigurationWithEngineCallbacks();
};

// 0x200675c0: use the engine's unregister callback for both variable lists.
void D3D8Renderer::VisitRendererConfigurationWithEngineCallbacks() {
    try {
        VisitRendererVariablesWithEngineCallback();
        OGLCvarCallback old = g_pfnRegister_cvar;
        g_pfnRegister_cvar = g_pfnUnregister_cvar;
        RegisterD3D8Cvars();
        g_pfnRegister_cvar = old;
    } OGL_CATCH("CRender3DD3D::mfUnRegisterVariables")
}
