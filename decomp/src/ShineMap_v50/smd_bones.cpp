#define SMD_EXTERN_REALLOC
#define SMD_EXTERN_GROW
#include "../ShineMap/smd.h"

struct BakeEffectorManager {
    BakeEffector* ResolveBakeEffector(const char* name, int arg1, int arg2, int arg3);
};

struct CResFile {
#ifdef SHINEMAP_V51
    uint CResFile_ReadEntryByName(const char* name);
#else
    int CResFile_ReadEntryByName(const char* name);
#endif
    void* CResFile_GetEntryBuffer(const char* name);
};

extern "C" {
extern int g_nSmdBoneLayout;
extern SmdDiskName* g_pSmdEffectorNames;
extern uchar* g_pSmdBoneEffectors;
extern short* g_pSmdCommands;
extern SmdDiskDepend* g_pSmdDepends;
extern SmdDiskJoint* g_pSmdJoints;
extern short* g_pSmdParents;
extern short* g_pSmdChildren;
extern SmdDiskWeight* g_pSmdWeights;
extern SmdDiskFace* g_pSmdFaces;
extern SmdDiskBone144* g_pSmdBones144;
extern SmdDiskBone124* g_pSmdBones124;
extern SmdDiskBone11c* g_pSmdBones11c;
extern SmdDiskTexCoord* g_pSmdTexCoords;
extern SmdDiskVertex* g_pSmdVertices;
extern void* g_pSmdReserved;
extern SmdDiskExtendedInfo* g_pSmdExtInfo;
extern SmdDiskInfo* g_pSmdInfo;
extern CResFile* g_pActiveSmdResFile;
extern BakeEffectorManager g_effectorManager;
extern BakeEffector* g_pDefaultEffector;
extern BakeEffector* g_pMissingEffector;
#ifdef SHINEMAP_V51
extern float g_flSmdScale;
#endif

int __cdecl DecomposeMatrixTransform(float* mat, float* outTrans, float* outScale, float* outQuat, float* outEuler);
double __cdecl fabs(double);
double __cdecl sqrt(double);
#pragma intrinsic(fabs, sqrt)

void __fastcall LoadSmdNodes(CSmdModel* model);
void __fastcall LoadSmdLinks(CSmdModel* model);
void __cdecl LoadSmdBoneFaces(CSmdBone* bone, int first_face, int face_count);
void __fastcall ResolveSmdRootBone(CSmdModel* model);
void __fastcall LinkSmdBoneParentsAndChildren(CSmdModel* model);
void __fastcall InitializeSmdBoneArrays(CSmdModel* model);
void __fastcall ConvertSmdSpaceAndMatrices(CSmdModel* model);
void __fastcall LoadSmdBonesV0(CSmdModel* model);
void __fastcall LoadSmdBonesV1(CSmdModel* model);
void __fastcall LoadSmdBonesV2(CSmdModel* model);
void __fastcall BuildSmdModelFromLumps(CSmdModel* model);
}

inline CSmdBone::CSmdBone(const char* label) {
    strcpy(name, label);
    alias_group_index = alias_index = -1;
    bounds_min[0] = bounds_min[1] = bounds_min[2] = 0;
    bounds_max[0] = bounds_max[1] = bounds_max[2] = 0;
    position[0] = position[1] = position[2] = 0;
    rotation[0] = rotation[1] = rotation[2] = 0;
    raw_bounds_min[0] = raw_bounds_min[1] = raw_bounds_min[2] = 0;
    raw_bounds_max[0] = raw_bounds_max[1] = raw_bounds_max[2] = 0;
    base_rotation[0] = base_rotation[1] = base_rotation[2] = 0;
    bounds2_min[0] = bounds2_min[1] = bounds2_min[2] = 0;
    bounds2_max[0] = bounds2_max[1] = bounds2_max[2] = 0;
    memset(bind_matrix, 0, sizeof(bind_matrix));
    bind_matrix[0] = bind_matrix[5] = bind_matrix[10] = bind_matrix[15] = 1;
    transform_flags = 0;
    selected_material = 0;
    material_index = 0;
    field_210 = 0;
    visibility_result = 0;
}

static __forceinline void AppendMaterial(TArray<BakeEffector*>& list, BakeEffector* p) {
    list.Append(p);
}

template<class T>
static __forceinline void LoadBoneEffects(CSmdBone* bone, T* src) {
    int count = src->effect_count;
    uchar* indices = g_pSmdBoneEffectors + src->first_effect;
    if (indices) {
        for (int i = 0; i < count; ++i) {
            char* name = g_pSmdEffectorNames[indices[i]];
            BakeEffector* effect;
            if (bone->vertex_count)
                effect = g_effectorManager.ResolveBakeEffector(name, -1, 4, 0);
            else
                effect = g_effectorManager.ResolveBakeEffector(name, -1, 3, 0);
            AppendMaterial(bone->materials, effect);
        }
    }
}

template<class T>
static __forceinline void AddItem(TArray<T>& array, T item) {
    int index = array.count++;
    if (array.count > array.capacity) {
        array.capacity = array.count + (array.count >> 2) + 0x20;
        array.data = (T*)ReallocateCompilerMemory(array.data, array.capacity * (int)sizeof(T), "TArray");
    }
    array[index] = item;
}

static __forceinline void InitCommands(TArray<SmdRenderItem>& array, int count) {
    array.data = 0;
    array.count = count;
    array.capacity = count;
    array.Realloc();
}

static __forceinline void AddBone(TArray<CSmdBone*>& array, CSmdBone* bone) {
    int index = array.count++;
    if (array.count > array.capacity) {
        array.capacity = array.count + (array.count >> 2) + 32;
        array.Realloc();
    }
    array[index] = bone;
}

static __forceinline void ScaleTriple(float* v, float scale) {
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
}

extern "C" {

#pragma inline_depth(2)
void __fastcall LoadSmdBonesV0(CSmdModel* model) {
#define SMD_BONE_LAYOUT 0x11c
#include "../ShineMap/smd_bones.inl"
#undef SMD_BONE_LAYOUT
}

void __fastcall LoadSmdBonesV1(CSmdModel* model) {
#define SMD_BONE_LAYOUT 0x124
#include "../ShineMap/smd_bones.inl"
#undef SMD_BONE_LAYOUT
}

void __fastcall LoadSmdBonesV2(CSmdModel* model) {
#define SMD_BONE_LAYOUT 0x144
#include "../ShineMap/smd_bones.inl"
#undef SMD_BONE_LAYOUT
}
#pragma inline_depth()

void __fastcall BuildSmdModelFromLumps(CSmdModel* model) {
#ifdef SHINEMAP_V51
    model->scale = g_flSmdScale * g_pSmdInfo->scale;
    if (model->scale <= 0.0f) model->scale = 1.0f;
#else
    model->scale = g_pSmdInfo->scale;
    if (model->scale == 0.0f) model->scale = 1.0f;
#endif
    if (!g_pSmdInfo->material[0])
        model->default_effector = g_pDefaultEffector;
    else
        model->default_effector = g_effectorManager.ResolveBakeEffector(g_pSmdInfo->material, -1, 4, 0);
    if (model->default_effector == g_pMissingEffector)
        model->default_effector = g_pDefaultEffector;
    LoadSmdNodes(model);
    LoadSmdLinks(model);
    if (!g_nSmdBoneLayout)
        LoadSmdBonesV0(model);
    else if (g_nSmdBoneLayout == 1)
        LoadSmdBonesV1(model);
    else
        LoadSmdBonesV2(model);
    ResolveSmdRootBone(model);
    LinkSmdBoneParentsAndChildren(model);
    InitializeSmdBoneArrays(model);
    if (g_pSmdDepends) {
        for (int i = 0; i < g_pSmdInfo->depends; ++i) {
            SmdDiskDepend* src = &g_pSmdDepends[i];
            SmdDepend dep;
            dep.count = src->count;
            for (int j = 0; j < src->count; ++j) {
                dep.vertices[j] = src->vertices[j];
                dep.bones[j] = src->bones[j];
            }
            int idx = model->depends.AddOne();
            model->depends[idx] = dep;
        }
    }
    ConvertSmdSpaceAndMatrices(model);
    model->BindSmdModelSkin(0);
    if (model->scale != 1.0f) {
        float factor = model->scale;
        for (int i = 0; i < model->vertices.Count(); ++i)
            ScaleTriple(model->vertices[i].position, factor);
        for (i = 0; i < model->bones.Count(); ++i) {
            CSmdBone* bone = model->bones[i];
            ScaleTriple(bone->center, factor);
            ScaleTriple(bone->base_translation, factor);
            ScaleTriple(bone->bounds_min, factor);
            ScaleTriple(bone->bounds_max, factor);
            ScaleTriple(bone->position, factor);
            ScaleTriple(bone->bind_matrix + 12, factor);
        }
    }
    model->bounds_min[0] = model->bounds_min[1] = model->bounds_min[2] = 99999.0f;
    model->bounds_max[0] = model->bounds_max[1] = model->bounds_max[2] = -99999.0f;
    for (int i = 0; i < model->bones.Count(); ++i) {
        CSmdBone* bone = model->bones[i];
        if (bone->flags & 1) continue;
        for (int k = 0; k < 3; ++k) {
            float value = bone->bounds_min[k];
            if (value < model->bounds_min[k]) model->bounds_min[k] = value;
            if (value > model->bounds_max[k]) model->bounds_max[k] = value;
        }
        for (k = 0; k < 3; ++k) {
            float value = bone->bounds_max[k];
            if (value < model->bounds_min[k]) model->bounds_min[k] = value;
            if (value > model->bounds_max[k]) model->bounds_max[k] = value;
        }
    }
}

#define READ_SECTION(key, type, dst) \
    size = g_pActiveSmdResFile->CResFile_ReadEntryByName(key); \
    dst = (type*)g_pActiveSmdResFile->CResFile_GetEntryBuffer(key)
#define LOAD_SECTION(key, type, dst, count, label) \
    READ_SECTION(key, type, dst); \
    if (size / sizeof(type) != count) { \
        PrintCompilerDiagnostic(3, "Incorrect size of " label " in file <%s>\n", model->name); \
        return; \
    }

#ifdef SHINEMAP_V51
} // extern "C"
void CSmdModel::ParseSmdModelArchive(float scale) {
    CSmdModel* model = this;
    g_flSmdScale = scale;
#else
void __fastcall ParseSmdModelArchive(CSmdModel* model) {
#endif
    g_nSmdBoneLayout = 0;
    g_pSmdInfo = 0;
    g_pSmdExtInfo = 0;
    g_pSmdReserved = 0;
    g_pSmdVertices = 0;
    g_pSmdTexCoords = 0;
    g_pSmdBones11c = 0;
    g_pSmdBones124 = 0;
    g_pSmdBones144 = 0;
    g_pSmdFaces = 0;
    g_pSmdWeights = 0;
    g_pSmdChildren = 0;
    g_pSmdParents = 0;
    g_pSmdJoints = 0;
    g_pSmdDepends = 0;
    g_pSmdCommands = 0;

    uint size;
    READ_SECTION("MModelInfo", SmdDiskInfo, g_pSmdInfo);
    if (size == sizeof(SmdDiskInfo) && g_pSmdInfo->version == 1) {
    } else if (size == sizeof(SmdDiskExtendedInfo) && g_pSmdInfo->version == 1) {
        g_pSmdExtInfo = (SmdDiskExtendedInfo*)g_pSmdInfo;
        g_nSmdBoneLayout = 1;
    } else {
        PrintCompilerDiagnostic(3, "Incorrect SMD file <%s>", model->name);
        return;
    }
    LOAD_SECTION("MVertexes", SmdDiskVertex, g_pSmdVertices, g_pSmdInfo->vertices, "Vertexes");
    LOAD_SECTION("MTexCoords", SmdDiskTexCoord, g_pSmdTexCoords, g_pSmdInfo->texcoords, "TexCoords");
    if (!g_nSmdBoneLayout) {
        LOAD_SECTION("MBones", SmdDiskBone11c, g_pSmdBones11c, g_pSmdInfo->bones, "Bones");
    } else {
        READ_SECTION("MBones", SmdDiskBone124, g_pSmdBones124);
        g_pSmdBones11c = (SmdDiskBone11c*)g_pSmdBones124;
        if (size / sizeof(SmdDiskBone124) != g_pSmdInfo->bones || size % sizeof(SmdDiskBone124)) {
            if (size / sizeof(SmdDiskBone144) != g_pSmdInfo->bones || size % sizeof(SmdDiskBone144)) {
                PrintCompilerDiagnostic(3, "Incorrect size of Bones in file <%s>\n", model->name);
                return;
            }
            g_pSmdBones144 = (SmdDiskBone144*)g_pSmdBones124;
            g_nSmdBoneLayout = 2;
        }
        LOAD_SECTION("MBoneEffectors", uchar, g_pSmdBoneEffectors, g_pSmdExtInfo->bone_effectors, "Bone Effectors");
        LOAD_SECTION("MNameEffectors", SmdDiskName, g_pSmdEffectorNames, g_pSmdExtInfo->effector_names, "Bone Effector Names");
    }
    LOAD_SECTION("MFaces", SmdDiskFace, g_pSmdFaces, g_pSmdInfo->faces, "Faces");
    LOAD_SECTION("MChilds", short, g_pSmdChildren, g_pSmdInfo->children, "Childs");
    LOAD_SECTION("MParents", short, g_pSmdParents, g_pSmdInfo->parents, "Parents");
    LOAD_SECTION("MWeights", SmdDiskWeight, g_pSmdWeights, g_pSmdInfo->weights, "Weights");
    LOAD_SECTION("MJoints", SmdDiskJoint, g_pSmdJoints, g_pSmdInfo->joints, "Joints");
    LOAD_SECTION("MRendCmds", short, g_pSmdCommands, g_pSmdInfo->commands, "RendCmds");
    LOAD_SECTION("MDepends", SmdDiskDepend, g_pSmdDepends, g_pSmdInfo->depends, "Depends");
    BuildSmdModelFromLumps(model);
    model->loaded = 1;
}
#undef LOAD_SECTION
#undef READ_SECTION

#ifndef SHINEMAP_V51
} // extern "C"
#endif
