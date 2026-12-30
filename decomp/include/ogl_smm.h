#ifndef SHINE_DECOMP_OGL_SMM_H
#define SHINE_DECOMP_OGL_SMM_H

#include "ogl_model.h"
#include "ogl_shader_eval.h"

struct OGLSmmVertex {
    uchar position[3], attribute;
};

struct OGLSmmFrame {
    float scale[3], translation[3];
    char name[16];
    OGLSmmVertex* compressed_vertices;
};

struct OGLSmmTriangle {
    unsigned short vertex_indices[3], texcoord_indices[3];
};

struct OGLSmmTexCoord {
    float s, t;
};

struct OGLSmmMeshRenderElement : OGLClientEffect {
    int unknown_18;
    OGLTArray<uint> indices, vertex_remap;

    virtual ~OGLSmmMeshRenderElement();
    virtual void Slot04(); // EmitModelSurfaceToRenderBatch
    void BlendCompressedMeshVertexPositions(int, OGLSmmVertex*, OGLSmmVertex*, OGLSmmVertex*,
                                            float*, float*, float*, float*);
};

struct OGLSmmModel : OGLModelBase {
    OGLTArray<OGLSmmFrame> frames;
    OGLTArray<OGLSmmTriangle> triangles;
    OGLTArray<OGLSmmTexCoord> texcoords;
    int vertex_count;
    OGLTArray<OGLEffector*> skins;
    OGLEffector* effector;
    uint fog_volume_index;
    OGLSmmMeshRenderElement* mesh;
    OGLSmmModel* next_lod;

    OGLSmmModel();
    virtual ~OGLSmmModel();
    virtual void LoadModel(); // LoadSmmMeshModel
    virtual void CullAndQueueInlineBrushModel(); // SelectCullAndQueueMeshModel
    int CullMeshModelAgainstFrustum(float (*corners)[3], OGLSceneRenderEntry* entity);
};

typedef char CheckSmmVertex[sizeof(OGLSmmVertex) == 4 ? 1 : -1];
typedef char CheckSmmFrame[sizeof(OGLSmmFrame) == 44 ? 1 : -1];
typedef char CheckSmmTriangle[sizeof(OGLSmmTriangle) == 12 ? 1 : -1];
typedef char CheckSmmTexCoord[sizeof(OGLSmmTexCoord) == 8 ? 1 : -1];
typedef char CheckSmmElement[sizeof(OGLSmmMeshRenderElement) == 52 ? 1 : -1];
typedef char CheckSmmModel[sizeof(OGLSmmModel) == 376 ? 1 : -1];

#endif
