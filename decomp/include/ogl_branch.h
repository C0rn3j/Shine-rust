#ifndef SHINE_DECOMP_OGL_BRANCH_H
#define SHINE_DECOMP_OGL_BRANCH_H

#include "ogl_procedural_mesh.h"
#include "ogl_random.h"

struct OGLProceduralBranch : OGLClientEffect {
    int detail_level;
    float step;
    OGLEffector *leaves, *bark;
    int iterations;
    float leaf_size, fullness, spread, balance, twist, decay, depth, tree_scale;
    int needs_rebuild;
    OGLProceduralBranchDetailMesh* detail_mesh;
    OGLStripMesh* circular_mesh;
    OGLProceduralRandomTreeNode* random_tree;
    int unknown_5c, unknown_60, unknown_64, unknown_68, unknown_6c;
    float radius, center[3], mins[3], maxs[3];

    OGLProceduralBranch();
    virtual ~OGLProceduralBranch();
    virtual int Slot08(uint, uint);
    virtual int Slot0c(uint);
    virtual void QueueSurface(OGLBspSurfaceLightmap*);
    virtual void QueueSurfaceWithLights(OGLBspSurfaceLightmap*, uint);
    virtual void* EmitInstance(int, int, int);
    virtual void CompileDisplayList();
    virtual int ParseParameters(OGLEffector*, char*);
    virtual void RebuildProceduralBranchGeometry();
    virtual void SetProceduralCircularParam(OGLEffector*);
    virtual void SetProceduralDetailParam(OGLEffector*);
    virtual void SetProceduralDetailSubdivisions(float*);
    virtual void SetProceduralBranchStep(float*);
    virtual void SetProceduralBranchPitch(float*);
    virtual void SetProceduralSmoothness(float*);
    virtual void SetProceduralBranchScale(float*);
    virtual void SetProceduralBranchParam38(float*);
    virtual void SetProceduralBranchAngle(float*);
    virtual void SetProceduralBranchParam48(float*);
    virtual void SetProceduralDetailLevel(int*);
    virtual void SetProceduralBranchCharacter(int*);
};
typedef char CheckBranchSize[sizeof(OGLProceduralBranch) == 152 ? 1 : -1];

struct OGLMeshBranch {
    uint *first, *second;
    OGLMeshBranch* children[2];
    OGLMeshBranch() : first(0), second(0) { children[0] = children[1] = 0; }
    OGLMeshBranch(OGLProceduralBranch*, OGLStripMesh*, OGLProceduralBranchDetailMesh*,
                  OGLProceduralRandomTreeNode*);
    OGLMeshBranch(OGLProceduralBranch*, OGLStripMesh*, OGLProceduralBranchDetailMesh*,
                  OGLProceduralRandomTreeNode*, const OGLMatrix4x4&, float, float, float, int);
    void BuildProceduralBranchMeshRecursive(OGLProceduralBranch*, OGLStripMesh*,
        OGLProceduralBranchDetailMesh*, OGLProceduralRandomTreeNode*, const OGLMatrix4x4&,
        float, float, float, int);
    ~OGLMeshBranch();
};
typedef char CheckMeshBranch[sizeof(OGLMeshBranch) == 16 ? 1 : -1];

struct OGLProceduralQuaternion {
    float w, x, y, z;
    OGLMatrix4x4 QuaternionToMatrix4x4Procedural() const;
};

#endif
