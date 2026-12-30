#include "ogl_texture.h"
#include "ogl_calls.h"
#include "ogl_cvars.h"

struct OGLMeshUV { float u, v; };
struct OGLStripMesh {
    uchar base[24];
    OGLTArray<OGLVec3> positions, normals;
    OGLTArray<OGLMeshUV> texcoords;
    OGLTArray<uint> indices, extra;
    int param;
    uint display_list;
    int strip_width;
    void* circle_samples;
    void CompileStripMeshDisplayList();
    void DrawStripMeshOrDisplayList(void*, OGLEffectorLayer*);
    void DrawStrips(int line);
};
typedef char CheckStripMesh[sizeof(OGLStripMesh) == 100 ? 1 : -1];

inline void OGLStripMesh::DrawStrips(int line) {
    int size = indices.count;
    int stride = (strip_width + 1) * 2;
    if (size % stride)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", "(size%stride)==0",
            "F:\\prejects\\shine2\\RENDERDLL\\RendGL_dll\\GLRERender.cpp", line);
    for (int i = 0; i < size; i += stride)
        glDrawElements(5, stride, 0x1405, indices.data + i);
    if (glUnlockArraysEXT) glUnlockArraysEXT();
    glDisableClientState(0x8075);
    glDisableClientState(0x8078);
}

void OGLStripMesh::CompileStripMeshDisplayList() {
    display_list = glGenLists(1);
    glNewList(display_list, 0x1300);
    glTexCoordPointer(2, 0x1406, 0, texcoords.data);
    glNormalPointer(0x1406, 0, normals.data);
    glDisableClientState(0x8076);
    glEnableClientState(0x8078);
    glEnableClientState(0x8075);
    glVertexPointer(3, 0x1406, 0, positions.data);
    if (glLockArraysEXT) glLockArraysEXT(0, positions.count);
    DrawStrips(51);
    glEndList();
}

void OGLStripMesh::DrawStripMeshOrDisplayList(void*, OGLEffectorLayer* layer) {
    glDisableClientState(0x8076);
    if (display_list && g_cvar_gl_PreBuildGeometry.integer_value) {
        if (!layer->texture_layers[0]->BindTextureLayerAndApplyTexgen(0, -1)) return;
        g_pActive_renderer->SetTextureEnvironmentModeCached(1, 0);
        g_pActive_renderer->OpenGLApplyPackedRenderState(layer->state_flags);
        glCallList(display_list);
        return;
    }
    glTexCoordPointer(2, 0x1406, 0, texcoords.data);
    glNormalPointer(0x1406, 0, normals.data);
    glEnableClientState(0x8078);
    glEnableClientState(0x8075);
    glVertexPointer(3, 0x1406, 0, positions.data);
    if (glLockArraysEXT) glLockArraysEXT(0, positions.count);
    if (!layer->texture_layers[0]->BindTextureLayerAndApplyTexgen(0, -1)) return;
    g_pActive_renderer->SetTextureEnvironmentModeCached(1, 0);
    g_pActive_renderer->OpenGLApplyPackedRenderState(layer->state_flags);
    DrawStrips(106);
}

struct OGLProceduralBranchDetailMesh {
    uchar base[0x28];
    int quad_count;
    uint display_list;
    OGLTArray<OGLVec3> positions, normals;
    OGLTArray<uint> colors;
    OGLTArray<OGLMeshUV> texcoords;
    OGLTArray<uint> extra;
    int pad;
    double scale;
    void CompileQuadMeshDisplayList();
    void DrawQuadMeshWithLayer(void*, OGLEffectorLayer*);
    void DrawQuads();
};
typedef char CheckQuadMesh[sizeof(OGLProceduralBranchDetailMesh) == 120 ? 1 : -1];

inline void OGLProceduralBranchDetailMesh::DrawQuads() {
    glBegin(7);
    int v = 0;
    for (int i = 0; i < quad_count; ++i) {
        glNormal3fv(&normals[i].flX);
        for (int j = 0; j < 4; ++j, ++v) {
            glTexCoord2fv(&texcoords[v].u);
            glColor3ubv((uchar*)&colors[v]);
            glVertex3fv(&positions[v].flX);
        }
    }
    glEnd();
}

void OGLProceduralBranchDetailMesh::CompileQuadMeshDisplayList() {
    display_list = glGenLists(1);
    glNewList(display_list, 0x1300);
    DrawQuads();
    glEndList();
}

void OGLProceduralBranchDetailMesh::DrawQuadMeshWithLayer(void*, OGLEffectorLayer* layer) {
    if (!layer->texture_layers[0]->BindTextureLayerAndApplyTexgen(0, -1)) return;
    g_pActive_renderer->OpenGLApplyPackedRenderState(layer->state_flags);
    g_pActive_renderer->SetTextureEnvironmentModeCached(1, 0);
    if (display_list && g_cvar_gl_PreBuildGeometry.integer_value) glCallList(display_list);
    else DrawQuads();
}
