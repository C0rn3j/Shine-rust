#include "ogl_procedural_mesh.h"
#include "ogl_renderer.h"
#include "ogl_calls.h"

extern "C" {
double __cdecl cos(double);
double __cdecl sin(double);
#pragma intrinsic(cos, sin)
extern OGLClientEffect* DAT_205427d4;
extern OGLRenderer* g_pRenderer;
extern OGLEffector* g_pCurrent_batch_effector;
extern int g_render_batch_vertex_count, g_render_batch_index_count;
}

OGLStripMesh::OGLStripMesh(OGLEffector* effect, int segments) : bark(effect), strip_width(segments) {
    circle_samples = new OGLMeshUV[segments + 1];
    kind = 15;
    active = 1;
    display_list = 0;
    for (int i = 0; i < strip_width + 1; ++i) {
        double angle = (1.0 / strip_width) * i * 6.283185307179586;
        circle_samples[i].u = (float)cos(angle);
        circle_samples[i].v = (float)sin(angle);
    }
}

OGLStripMesh::~OGLStripMesh() {
    delete[] circle_samples;
    if (display_list) glDeleteLists(display_list, 1);
}

int OGLStripMesh::AppendProceduralMeshVertex(const OGLVec3& normal, const OGLMeshUV& uv,
                                             const OGLVec3& position, float scale) {
    int index = positions.count;
    if (normals.count != index || texcoords.count != index)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "(normals.Num()==index)&&(texcoords.Num()==index)",
            "F:\\prejects\\shine2\\RENDERDLL\\Common\\RendElements\\ProcTree\\Branches.cpp", 46);
    positions.Append(OGLVec3(scale * position.flX, scale * position.flY, scale * position.flZ));
    normals.Append(normal);
    texcoords.Append(uv);
    return index;
}

void OGLStripMesh::AppendProceduralMeshIndex(int index) {
    indices.Append(index);
}

void OGLStripMesh::Slot04() {
    DAT_205427d4 = this;
    g_render_batch_vertex_count = g_render_batch_index_count = 0;
    ++g_pRenderer->batch_counters.batches;
    g_pRenderer->batch_counters.vertices += positions.count;
    g_pRenderer->batch_counters.indices += indices.count;
    g_pRenderer->batch_counters.layer_indices += g_pCurrent_batch_effector->layers.count * indices.count;
}

OGLProceduralBranchDetailMesh::OGLProceduralBranchDetailMesh(OGLEffector* effect, int param, float size)
    : leaves(effect), leaf_size(size), param24(param), quad_count(0), scale(1.0) {
    // The detail constructor leaves display_list untouched.
    kind = 14;
    active = 1;
}

OGLProceduralBranchDetailMesh::~OGLProceduralBranchDetailMesh() {
    if (display_list) glDeleteLists(display_list, 1);
}

void OGLProceduralBranchDetailMesh::Slot04() {
    DAT_205427d4 = this;
    g_render_batch_vertex_count = g_render_batch_index_count = 0;
    ++g_pRenderer->batch_counters.batches;
    g_pRenderer->batch_counters.vertices += positions.count;
    int count = positions.count * 4;
    g_pRenderer->batch_counters.indices += count;
    g_pRenderer->batch_counters.layer_indices += g_pCurrent_batch_effector->layers.count * count;
}
