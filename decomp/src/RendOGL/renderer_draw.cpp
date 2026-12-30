#include "ogl_texture.h"
#include "ogl_calls.h"
#include "ogl_effector.h"

extern "C" {
extern int* g_pScreen_cursor_x;
char* __cdecl FormatIntoSharedStringBuffer(const char*, ...);
void __cdecl EffectorDrawCb_20072800(void*);
void __cdecl DrawEffectorLayerIndexedTriangles(void*);
void __cdecl DrawEffectorLayerIndexedStrips(void*);
void __cdecl EffectorDrawCb_20072930(void*);
void __cdecl EffectorDrawCb_20073b10(void*);
void __cdecl NoopWaterProcedureMethod() {}
}

void* OGLRenderer::GetEffectorDrawRoutineByMode(int mode) {
    switch (mode) {
    case 0:
    case 4: return (void*)EffectorDrawCb_20072800;
    case 3: return (void*)NoopWaterProcedureMethod;
    case 2: return (void*)DrawEffectorLayerIndexedStrips;
    case 1: return (void*)DrawEffectorLayerIndexedTriangles;
    case 5: return (void*)EffectorDrawCb_20072930;
    case 6: return (void*)EffectorDrawCb_20073b10;
    default: return 0;
    }
}

void OGLRenderer::SetClearColorAndClearBuffers(float r, float g, float b, float a, uint flags) {
    uint mask = 0;
    glClearColor(r, g, b, a);
    if (flags & 1) mask |= 0x4000;
    if (flags & 2) mask |= 0x100;
    glClear(mask);
}

void OGLRenderer::DrawImmediatePoints3D(OGLVec3* vertices, int count, float* color, uint flags) {
    OpenGLApplyPackedRenderState((flags & 1) ? 0x10065 : flags | 0x10000);
    glColor4fv(color);
    glBegin(0);
    for (int i = 0; i < count; ++i) glVertex3fv(&vertices[i].flX);
    glEnd();
}

void OGLRenderer::DrawImmediateLineStrip3D(OGLVec3* vertices, int count, float* color, uint flags) {
    OpenGLApplyPackedRenderState((flags & 1) ? 0x10065 : flags | 0x10000);
    glColor4fv(color);
    glBegin(3);
    for (int i = 0; i < count; ++i) glVertex3fv(&vertices[i].flX);
    glEnd();
}

void OGLRenderer::DrawTextureSubrectByRegistryIndex(int index, OGLRectXYWH* screen,
                                                   OGLRectXYWH* source, float* color, uint flags) {
    DrawTextureSubrect2D(g_ppTexture_registry_items[index], screen, source, color, flags);
}

void OGLRenderer::DrawTextureQuadByRegistryIndex(int index, int x, int y, int w, int h, uint flags) {
    DrawTextureQuad2D(g_ppTexture_registry_items[index], x, y, w, h, flags);
}

int OGLRenderer::LoadTextureAndGetRegistryIndex(char* name, int unused) {
    OGLTextureInfo* texture = LoadTextureFromArchiveOrImage(name, 0x4003, 0, 0, -1, 0);
    if (!texture) return 0;
    return texture->registry_index;
}

int OGLRenderer::LoadAndDrawTextureQuadByName(char* name, int x, int y, int w, int h, uint flags) {
    OGLTextureInfo* texture = LoadTextureFromArchiveOrImage(name, 0x4003, 0, 0, -1, 0);
    if (!texture) return 0;
    return DrawTextureQuad2D(texture, x, y, w, h, flags);
}

void CLightOGL::DisableSecondTextureUnit() {
    SelectGlobalTextureUnitCached(0);
    SetSecondTextureUnitEnabled(0);
}

void OGLRenderer::DrawTextureAndEffectorUsageOverlay() {
    *g_pScreen_cursor_x = 4;
    DrawFormattedFontText((int)FormatIntoSharedStringBuffer("Used %d Total Textures\n",
                          g_nTexture_registry_count), 3, -1, 1);
    *g_pScreen_cursor_x = 4;
    DrawFormattedFontText((int)FormatIntoSharedStringBuffer("Used %d Total Effectors\n",
                          g_nEffector_count), 3, -1, 1);
    int i;
    for (i = g_nCopy_effector_base; i < 2048 && g_effectorRegistry[i]; ++i) {}
    i -= g_nCopy_effector_base;
    *g_pScreen_cursor_x = 4;
    DrawFormattedFontText((int)FormatIntoSharedStringBuffer("Used %d Total Copy Effectors\n\n",
                          i), 3, -1, 1);
}
