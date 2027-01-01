#include "ogl_tagged_new.h"
#include "ogl_renderer.h"
#include "ogl_smd.h"
#include "ogl_effector.h"
#include "ogl_shader_eval.h"
#include "ogl_surface_elements.h"
#include "ogl_particle.h"

struct OGLBlendElem : OGLRenderElementBase {
    uint light_mask;
    int light_frame;
    float width, height;
    int orient_count;
    OGLSpriteOrientBasis* orient_ptrs[16];
    int rgb_style, alpha_style, sprite_type;
    float rgb_decay_duration, alpha_decay_duration;
    float rgb_decay_start, rgb_decay_end, alpha_decay_start, alpha_decay_end;

    OGLBlendElem() {
        width = height = 0.0f;
        rgb_style = 0;
        sprite_type = 0;
        rgb_decay_duration = 0.0f;
    }

    void SetDefaultOrientation() {
        orient_count = 1;
        width = 8.0f;
        height = 8.0f;
        orient_ptrs[0] = g_aEffector_orient_bases;
    }
};

struct OGLPolyBlendElem : OGLBlendElem {
    static void* operator new(uint size) { return ::operator new(size, "new CREPolyBlend"); }
    virtual ~OGLPolyBlendElem();
    OGLPolyBlendElem() {
        field_04 = 5;
        rgb_decay_start = rgb_decay_end = 0.0f;
    }
};
typedef char CheckPolyBlendSize[sizeof(OGLPolyBlendElem) == 0x88 ? 1 : -1];

struct OGLAnimPolyBlendElem : OGLBlendElem {
    static void* operator new(uint size) { return ::operator new(size, "new CREAnimPolyBlend"); }
    int unknown_88;
    virtual ~OGLAnimPolyBlendElem();
    OGLAnimPolyBlendElem() { field_04 = 6; }
};
typedef char CheckAnimPolyBlendSize[sizeof(OGLAnimPolyBlendElem) == 0x8c ? 1 : -1];

struct OGLParticleSprayElem : OGLClientEffect {
    static void* operator new(uint size) { return ::operator new(size, "new CREParticleSpray"); }
    struct SprayData : OGLParticleSprayData { SprayData(); } data;
    OGLParticle *free_head, *secondary_free_head, *pool, *secondary_pool;
    int last_frame;
    virtual ~OGLParticleSprayElem();
    int InitializeParticleSprayDefaults(OGLParticleSprayData*);
    OGLParticleSprayElem() {
        active |= 1;
        kind = 9;
        InitializeParticleSprayDefaults(&data);
    }
};
typedef char CheckParticleSpraySize[sizeof(OGLParticleSprayElem) == 0x2c4 ? 1 : -1];

struct OGLProceduralBranchElem : OGLRenderElementBase {
    uchar pad_10[0x88];
    OGLProceduralBranchElem();
};
typedef char CheckBranchSize[sizeof(OGLProceduralBranchElem) == 0x98 ? 1 : -1];

struct OGLTerrainElem : OGLRenderElementBase {
    static void* operator new(uint size) { return ::operator new(size, "new CRETerrain"); }
    uchar pad_10[0x1120];
    OGLTerrainElem();
};
typedef char CheckTerrainSize[sizeof(OGLTerrainElem) == 0x1130 ? 1 : -1];

struct OGLSkyZoneElem : OGLRenderElementBase {
    uchar pad_10[0x3c];
    int field_4c;
    virtual ~OGLSkyZoneElem();
    OGLSkyZoneElem() {
        field_08 |= 5;
        field_04 = 17;
        field_4c = 0;
    }
};
typedef char CheckSkyZoneSize[sizeof(OGLSkyZoneElem) == 0x50 ? 1 : -1];

struct OGLBaseElem64 : OGLRenderElementBase {
    uchar pad_10[0x30];
    OGLBaseElem64();
};
typedef char CheckBaseElem64Size[sizeof(OGLBaseElem64) == 0x40 ? 1 : -1];

// 0x2004c510; the switch table at 0x2004c800 covers types 5 through 17.
OGLRenderElementBase* OGLRendererBase::CreateRenderElementByType(int type) {
    OGLRenderElementBase* result = 0;
    switch (type) {
    case 5: {
        OGLPolyBlendElem* elem = new OGLPolyBlendElem();
        elem->SetDefaultOrientation();
        result = elem;
        break;
    }
    case 6: {
        OGLAnimPolyBlendElem* elem = new OGLAnimPolyBlendElem();
        elem->SetDefaultOrientation();
        result = elem;
        break;
    }
    case 9:
        result = (OGLRenderElementBase*)new OGLParticleSprayElem();
        break;
    case 16:
        result = new OGLTerrainElem();
        break;
    case 17:
        result = new OGLSkyZoneElem();
        break;
    case 13:
        result = new OGLProceduralBranchElem();
        break;
    case 12:
        result = new OGLBaseElem64();
        break;
    }
    return result;
}
