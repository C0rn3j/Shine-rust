#include "ogl_renderer.h"
#include "ogl_cvars.h"

extern "C" {
__declspec(dllimport) int __cdecl _putenv(const char*);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
OGLRenderer* g_pActive_renderer;
int g_nRender_frame_counter;
int DAT_200a4350;
}

OGLByteArray::~OGLByteArray() {
    if (count < 0)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayNum>=0", "..\\..\\Shared/TCommon.h", 729);
    if (capacity < count)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayMax>=ArrayNum", "..\\..\\Shared/TCommon.h", 730);
    RemoveByteArrayRange(0, count);
}

OGLRendererBase::~OGLRendererBase() {}

OGLRenderer::~OGLRenderer() {
    VisitRendererConfigurationWithEngineCallbacks();
}

OGLRenderer::OGLRenderer(uint first, uint second) {
    windows_gl_initialized = 0;
    g_pActive_renderer = this;
    memset(&windows_display, 0, 0x918);
    sentinel_430c = -1;
    sentinel_4314 = -1;
    g_nRender_frame_counter = 0;
    opengl_log_file = 0;
    unknown_4324 = unknown_4328 = 0;
    feature_flags &= ~0x1000;
    OpenGLRegisterConfigurationVariables();
    _putenv("FX_GLIDE_NO_SPLASH=0");
    overbright_bits = 0;
}

uchar* OGLRenderer::GetRendererBuffer448c() { return gamma_table; }
uchar* OGLRenderer::GetRendererBuffer458c() { return identity_table; }
int OGLRendererBase::GetWindowsGLInitializedFlag() { return windows_gl_initialized; }
int OGLRendererBase::GetFactoryInitializedValue() { return DAT_200a4350; }

int OGLRendererBase::GetStencilShadowStateForElement() {
    if (g_cvar_r_Shadows.integer_value && stencil_bits >= 4)
        return g_cvar_r_Shadows.integer_value;
    return 0;
}

void OGLRendererBase::SelectRendererFontIndex(int index) {
    if (index >= 4 || index < 0) index = 0;
    selected_font_index = index;
}

int OGLRendererBase::GetRendererFontIndex() { return selected_font_index; }

OGLStartupFont* OGLRendererBase::GetSelectedRendererFontSlot() {
    return &fonts[selected_font_index];
}

void OGLRendererBase::GetFontGlyphSizeByCharacterCode(int code, int* width, int* height) {
    *width = fonts[selected_font_index].metrics[code - 33].width;
    *height = fonts[selected_font_index].metrics[code - 33].height;
}

int OGLRendererBase::GetFontGlyphWidthByCharacterCode(int code) {
    return fonts[selected_font_index].metrics[code - 33].width;
}

int OGLRendererBase::GetFontGlyphHeightByCharacterCode(int code) {
    return fonts[selected_font_index].metrics[code - 33].height;
}
