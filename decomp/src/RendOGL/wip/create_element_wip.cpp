#include "ogl_tagged_new.h"
#include "ogl_renderer.h"
#include "ogl_smd.h"
#include "ogl_effector.h"
#include "ogl_shader_eval.h"
#include "ogl_surface_elements.h"

struct OGLPolyBlendElem : OGLRenderElementBase {
    uchar pad_10[0x78];
    OGLPolyBlendElem();
};
typedef char CheckPolyBlendSize[sizeof(OGLPolyBlendElem) == 0x88 ? 1 : -1];

struct OGLAnimPolyBlendElem : OGLRenderElementBase {
    uchar pad_10[0x7c];
    OGLAnimPolyBlendElem();
};
typedef char CheckAnimPolyBlendSize[sizeof(OGLAnimPolyBlendElem) == 0x8c ? 1 : -1];

struct OGLParticleSprayElem : OGLRenderElementBase {
    uchar pad_10[0x2b4];
    OGLParticleSprayElem();
};
typedef char CheckParticleSpraySize[sizeof(OGLParticleSprayElem) == 0x2c4 ? 1 : -1];

struct OGLProceduralBranchElem : OGLRenderElementBase {
    uchar pad_10[0x88];
    OGLProceduralBranchElem();
};
typedef char CheckBranchSize[sizeof(OGLProceduralBranchElem) == 0x98 ? 1 : -1];

struct OGLTerrainElem : OGLRenderElementBase {
    uchar pad_10[0x1120];
    OGLTerrainElem();
};
typedef char CheckTerrainSize[sizeof(OGLTerrainElem) == 0x1130 ? 1 : -1];

struct OGLSkyZoneElem : OGLRenderElementBase {
    uchar pad_10[0x40];
    OGLSkyZoneElem();
};
typedef char CheckSkyZoneSize[sizeof(OGLSkyZoneElem) == 0x50 ? 1 : -1];

struct OGLBaseElem64 : OGLRenderElementBase {
    uchar pad_10[0x30];
    OGLBaseElem64();
};
typedef char CheckBaseElem64Size[sizeof(OGLBaseElem64) == 0x40 ? 1 : -1];

struct OGLCreateElemRenderer : OGLRenderer {
    OGLRenderElementBase* CreateRenderElementByType(int type);
};

// 0x2004c510: OGLRenderer::CreateRenderElementByType
OGLRenderElementBase* OGLCreateElemRenderer::CreateRenderElementByType(int type) {
    switch (type) {
    case 5:
        return new ("new CREPolyBlend") OGLPolyBlendElem();
    case 6:
        return new ("new CREAnimPolyBlend") OGLAnimPolyBlendElem();
    case 9:
        return new ("new CREParticleSpray") OGLParticleSprayElem();
    case 12:
        return new OGLBaseElem64();
    case 13:
        return new OGLProceduralBranchElem();
    case 16:
        return new ("new CRETerrain") OGLTerrainElem();
    case 17:
        return new OGLSkyZoneElem();
    }
    return 0;
}
