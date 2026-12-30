#ifndef SHINE_DECOMP_OGL_SMD_H
#define SHINE_DECOMP_OGL_SMD_H

#include "ogl_array.h"
#include "ogl_model.h"
#include "ogl_render_key.h"

struct OGLStride2  { uchar b[2];  };
struct OGLStride4  { uchar b[4];  };
struct OGLStride8  { uchar b[8];  };
struct OGLStride12 { uchar b[12]; };
struct OGLStride14 {
    short vertices[4];
    uchar bones[4];
    short count;
};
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

struct OGLSmdBone;
struct OGLClientEffect;
struct OGLSmdBoneLink {
    OGLSmdBone* bone;
    short* source_index;
};
struct OGLSmdWeight {
    float weight;
    int vertex;
};
struct OGLSmdJoint {
    float position[3];
    int bone_index[2];
    OGLTArray<OGLSmdWeight> weights[2];
    uint endpoint_flags[2];
    ~OGLSmdJoint();
};
struct OGLSmdJointInfluence {
    int child, other_bone, count;
    OGLSmdWeight* weights;
};
struct OGLSmdDependencyGroup {
    int count, vertex;
    int bones[3], vertices[3];
};
typedef char CheckSmdDependencyGroup[sizeof(OGLSmdDependencyGroup) == 32 ? 1 : -1];
typedef char CheckSmdJoint[sizeof(OGLSmdJoint) == 52 ? 1 : -1];
typedef char CheckSmdInfluence[sizeof(OGLSmdJointInfluence) == 16 ? 1 : -1];
struct OGLSmdAnimationResource;
struct OGLEffector;

struct OGLSmdFace {
    short vertices[3], texcoords[3];
    ~OGLSmdFace() {}
};
struct OGLSmdRenderItem { short command; };
struct OGLSmdShadowEdge { uint value; };
struct OGLSmdShadowFace { uint value; };
typedef char CheckSmdFace[sizeof(OGLSmdFace) == 12 ? 1 : -1];

struct OGLSmdBone {
    int index;
    char name[64];
    float bounds_min[3], bounds_max[3], radius, center[3];
    float hierarchy_matrix[16], inverse_matrix[16], render_matrix[16];
    float position[3], rotation[3];
    short field_144;
    short nAlias_group_index;   // +0x146
    float bind_matrix[16], base_translation[3], base_rotation[3];
    float translation_1a0[12]; // translation followed by three affine columns
    uint transform_flags;
    uint flags;
    int field_1d8, pose_generation;
    int first_vertex, vertex_count;
    OGLTArray<OGLSmdFace> faces;
    OGLTArray<OGLSmdBoneLink*> parents, children;
    int material_index;
    OGLEffector* selected_material;
    OGLTArray<OGLEffector*> materials;
    OGLTArray<OGLSmdRenderItem> render_items;
    int visibility_result, batch_index_count;
    OGLClientEffect *mesh, *shadow;
    OGLTArray<struct OGLSmdShadowEdge> shadow_edges;
    OGLTArray<struct OGLSmdShadowFace> shadow_faces;
    OGLTArray<OGLSmdJointInfluence> influences;
    OGLTArray<OGLSmdDependencyGroup> depend_groups;
    int fog_volume_index;
    OGLSmdBone(const char*);
    ~OGLSmdBone();
    int FindBoneMaterialIndexByName(char*);
};

struct OGLSmdAlias {
    char name[64];
    int bone_index;
};

struct OGLSmdAliasGroup {
    char name[64];
    OGLTArray<int> bone_indices;
    float take_damage;          // +0x4c
    int type;                   // +0x50
};

struct OGLSmdVertex {
    OGLVec3 position;
    OGLVec3 normal;
    uint flags;
    uint field_1c;

    OGLSmdVertex() {}
    OGLSmdVertex(const OGLSmdVertex& src) { *this = src; }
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

    OGLSmdTexCoord() {}
    OGLSmdTexCoord(const OGLSmdTexCoord& src) { *this = src; }
    ~OGLSmdTexCoord() {}
    OGLSmdTexCoord& operator=(const OGLSmdTexCoord& src) {
        u = src.u;
        v = src.v;
        return *this;
    }
};

typedef char OGLSmdVertex_size_check[(sizeof(OGLSmdVertex) == 32) ? 1 : -1];
typedef char OGLSmdTexCoord_size_check[(sizeof(OGLSmdTexCoord) == 8) ? 1 : -1];

struct OGLSmdModel : OGLModelBase {
    OGLSmdModel();
    virtual ~OGLSmdModel();
    virtual void LoadModel();
    virtual void CullAndQueueInlineBrushModel();
    virtual void Slot0c(uint) {}
    void UpdateAndQueueSmdModel(OGLSmdModel*);
    int TraceAgainstAnimatedSmdBoneBounds(void*, OGLTraceResult*, OGLTraceQuery*, void*);
    void GetSmdBoneWorldPosition(int, char*, float*);
    void ReleaseSmdBoneRenderData();
    void AppendSmdSectionStride32Records();
    void LoadSmdJointsAndWeights();
    void LinkSmdBoneHierarchy();
    void LoadSmdDefaultMaterial();
    void BuildSmdModelFromSections();
    void LoadSmdBonesRecord11c();
    void LoadSmdBonesRecord124();
    void LoadSmdBonesRecord144();
    void LoadSmdAnimationScript();
    void PrepareSmdBoneGeometry();
    void BuildSmdBoneJointInfluences(int, OGLSmdBone*, uchar*);
    void FinalizeSmdModelCoordinates();
    void ApplySmdMaterialSelections(OGLSmdModelAnimState*, struct OGLModelEntityState*);
    OGLSmdAnimationResource* FindOrCreateAnimationResource(char*);
    void LoadTemporarySmdAnimationResource(char*);
    OGLTArray<OGLSmdVertex> vertices;           // +0x134
    OGLTArray<OGLSmdTexCoord> texcoords;        // +0x140
    OGLTArray<OGLSmdBone*> bones;               // +0x14c
    OGLTArray<OGLSmdJoint*> joints;
    OGLTArray<OGLStride14> depends;
    OGLSmdBoneLink* root;
    float scale;
    int no_joints_or_depends, no_geometry;
    OGLSmdAnimationResource* animation;
    OGLEffector *default_effector, *active_effector;
    OGLTArray<OGLSmdAlias> aliases;
    OGLTArray<OGLSmdAliasGroup*> alias_groups;  // +0x198
    OGLSmdModel* next_lod;

    OGLSmdBone* FindSmdBoneByBaseName(char*);
    void UpdateSmdBoneHierarchyTransforms(OGLSmdBoneLink*, float*);
    int StartSmdAnimationActionWithFrameRanges(OGLSmdModelAnimState*, char*, uint,
        int, int, int, int, OGLSmdActionFrameEvent*, OGLActionCompletion, float, int);
    int UpdateSmdActionsWithoutEventTimingWrite(OGLSmdModelAnimState*, void*, float);
    int UpdateSmdActionsWithEventTiming(OGLSmdModelAnimState*, void*, float);
    int ClearSmdActionSlotsByMask(OGLSmdModelAnimState*, uint);
    int SetSmdModelActionParameterByName(OGLSmdModelAnimState*, uint, char*, float);
    int GetSmdBoneAttachmentWorldPosition(OGLSmdModelAnimState*, char*, float*);
    int LookupSmdNamedBoneAliasIndex(char*);
    void GetSmdBoneBounds(int, float*, float*);
    int ReturnOneSmdModelSlot(int arg1, int arg2, int arg3, int arg4);
    float GetSmdBoneGroupDamageFactor(int bone_index);
    int GetSmdBoneGroupIndex(int bone_index);
    uint AddSmdBoneGroupValue(void* blend_state, float delta, int bone_index, float min_value, float max_value);
    int AddAllSmdBoneGroupValues(void* blend_state, float delta, float min_value, float max_value);
    int GetSmdBoneGroupFlags(int bone_index);
    int GetSmdBoneMaterialCount(int bone_index);
    int GetSmdBoneCount();
    int GetSmdBoneGroupCount();
    int SaveSmdModelActionSlotState(OGLSmdModelAnimState*, float);
    int ApplySmdModelActionTracks(OGLSmdModelAnimState*, int);
    int ApplySmdModelActionPose(OGLSmdModelAnimState*, int, float);
};

typedef char CheckSmdBone[sizeof(OGLSmdBone) == 624 ? 1 : -1];
typedef char CheckSmdModel[sizeof(OGLSmdModel) == 424 ? 1 : -1];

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
