#ifndef SHINE_DECOMP_OGL_SMD_H
#define SHINE_DECOMP_OGL_SMD_H

#include "ogl_array.h"
#include "ogl_render_key.h"

struct OGLStride2  { uchar b[2];  };
struct OGLStride4  { uchar b[4];  };
struct OGLStride8  { uchar b[8];  };
struct OGLStride12 { uchar b[12]; };
struct OGLStride14 { uchar b[14]; };
struct OGLStride16 { uchar b[16]; };
struct OGLStride24 { uchar b[24]; };
struct OGLStride32 { uchar b[32]; };
struct OGLStride44 { uchar b[44]; };
struct OGLStride56 { uchar b[56]; };
struct OGLStride68 { uchar b[68]; };

typedef char OGLStride2_check [(sizeof(OGLStride2)  ==  2) ? 1 : -1];
typedef char OGLStride4_check [(sizeof(OGLStride4)  ==  4) ? 1 : -1];
typedef char OGLStride8_check [(sizeof(OGLStride8)  ==  8) ? 1 : -1];
typedef char OGLStride12_check[(sizeof(OGLStride12) == 12) ? 1 : -1];
typedef char OGLStride14_check[(sizeof(OGLStride14) == 14) ? 1 : -1];
typedef char OGLStride16_check[(sizeof(OGLStride16) == 16) ? 1 : -1];
typedef char OGLStride32_check[(sizeof(OGLStride32) == 32) ? 1 : -1];
typedef char OGLStride44_check[(sizeof(OGLStride44) == 44) ? 1 : -1];
typedef char OGLStride68_check[(sizeof(OGLStride68) == 68) ? 1 : -1];

struct OGLSmdBone {
    uchar pad_000[0x146];
    short nAlias_group_index;   // +0x146
    uchar pad_148[0x0d0];
    int material_count;         // +0x218
};

struct OGLSmdAliasGroup {
    uchar pad_00[0x4c];
    float take_damage;          // +0x4c
    int type;                   // +0x50
};

struct OGLSmdVertex {
    OGLVec3 position;
    OGLVec3 normal;
    uint flags;
    uint field_1c;

    ~OGLSmdVertex() {}
    OGLSmdVertex& operator=(const OGLSmdVertex& src) {
        position.flX = src.position.flX;
        position.flY = src.position.flY;
        position.flZ = src.position.flZ;
        normal.flX = src.normal.flX;
        normal.flY = src.normal.flY;
        normal.flZ = src.normal.flZ;
        flags = src.flags;
        // Append leaves the last word of the destination untouched.
        return *this;
    }
};

struct OGLSmdTexCoord {
    float u, v;

    ~OGLSmdTexCoord() {}
    OGLSmdTexCoord& operator=(const OGLSmdTexCoord& src) {
        u = src.u;
        v = src.v;
        return *this;
    }
};

typedef char OGLSmdVertex_size_check[(sizeof(OGLSmdVertex) == 32) ? 1 : -1];
typedef char OGLSmdTexCoord_size_check[(sizeof(OGLSmdTexCoord) == 8) ? 1 : -1];

struct OGLSmdModel {
    uchar pad_000[0x134];
    OGLTArray<OGLSmdVertex> vertices;           // +0x134
    OGLTArray<OGLSmdTexCoord> texcoords;        // +0x140
    OGLTArray<OGLSmdBone*> bones;               // +0x14c
    uchar pad_158[0x040];
    OGLTArray<OGLSmdAliasGroup*> alias_groups;  // +0x198

    int ReturnOneSmdModelSlot(int arg1, int arg2, int arg3, int arg4);
    float GetSmdBoneGroupDamageFactor(int bone_index);
    int GetSmdBoneGroupIndex(int bone_index);
    uint AddSmdBoneGroupValue(void* blend_state, float delta, int bone_index, float min_value, float max_value);
    int AddAllSmdBoneGroupValues(void* blend_state, float delta, float min_value, float max_value);
    int GetSmdBoneGroupFlags(int bone_index);
    int GetSmdBoneMaterialCount(int bone_index);
    int GetSmdBoneCount();
    int GetSmdBoneGroupCount();
};

struct OGLRenderElementBase {
    virtual void RenderElementNoOp();
    int field_04;
    int field_08;
    int field_0c;

    OGLRenderElementBase();
    void* DeleteSmdRenderElementBase(uchar flags);
    int CheckElementSphereOutsideFrustum(struct OGLSceneRenderEntry*);
    int ValidateEffectorTextureSequenceLinks(struct OGLEffector*, OGLSceneRenderEntry*, float);
};

typedef char OGLRenderElementBase_size_check[(sizeof(OGLRenderElementBase) == 16) ? 1 : -1];

struct OGLSmdShaderRef {
    uint pad_00;
    uint sort_bits;         // +0x04
    uchar pad_08[0x108];
    uint render_element;    // +0x110
};

struct OGLSmdBoneRenderData {
    uchar pad_000[0x1e4];
    int use_geom_bone;          // +0x1e4
    uchar pad_1e8[0x028];
    OGLSmdShaderRef* shader;    // +0x210
    uchar pad_214[0x058];
    uint key_flags;             // +0x26c
};

struct OGLSmdGeometryBone {
    uchar pad_000[0x234];
    uint fallback_element;      // +0x234
    uint primary_element;       // +0x238
};

#endif
