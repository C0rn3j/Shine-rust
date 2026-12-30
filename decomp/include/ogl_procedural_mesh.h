#ifndef SHINE_DECOMP_OGL_PROCEDURAL_MESH_H
#define SHINE_DECOMP_OGL_PROCEDURAL_MESH_H

#include "ogl_shader_eval.h"

struct OGLMeshUV { float u, v; };
struct OGLStripMesh : OGLClientEffect {
    OGLTArray<OGLVec3> positions, normals;
    OGLTArray<OGLMeshUV> texcoords;
    OGLTArray<uint> indices, extra;
    OGLEffector* bark;
    uint display_list;
    int strip_width;
    OGLMeshUV* circle_samples;

    OGLStripMesh(OGLEffector* bark, int segments);
    virtual ~OGLStripMesh();
    virtual void Slot04();
    virtual void DrawWithLayer(void*, OGLEffectorLayer*);
    virtual void CompileDisplayList();
    void DrawStrips(int line);
    int AppendProceduralMeshVertex(const OGLVec3& normal, const OGLMeshUV& uv,
                                   const OGLVec3& position, float scale);
    void AppendProceduralMeshIndex(int index);
};
typedef char CheckStripMesh[sizeof(OGLStripMesh) == 100 ? 1 : -1];

struct OGLProceduralBranchDetailMesh : OGLClientEffect {
    OGLEffector* leaves;
    int unknown1c;
    float leaf_size;
    int param24, quad_count;
    uint display_list;
    OGLTArray<OGLVec3> positions, normals;
    OGLTArray<uint> colors;
    OGLTArray<OGLMeshUV> texcoords;
    OGLTArray<uint> extra;
    int pad;
    double scale;

    OGLProceduralBranchDetailMesh(OGLEffector*, int, float);
    virtual ~OGLProceduralBranchDetailMesh();
    virtual void Slot04();
    virtual void DrawWithLayer(void*, OGLEffectorLayer*);
    virtual void CompileDisplayList();
    void DrawQuads();
    void AppendProceduralBranchTipGeometry(const OGLMatrix4x4& transform, float tree_scale);
};
typedef char CheckQuadMesh[sizeof(OGLProceduralBranchDetailMesh) == 120 ? 1 : -1];

#endif
