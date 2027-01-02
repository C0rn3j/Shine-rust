#ifndef SHINEMAP_SMD_H
#define SHINEMAP_SMD_H

typedef unsigned char uchar;
typedef unsigned short ushort;
typedef unsigned int uint;

extern "C" {
void* __cdecl AllocateCompilerMemory(unsigned int size);
void* __cdecl ReallocateCompilerMemory(void* ptr, unsigned int size, const char* tag);
void __cdecl FreeCompilerMemory(void* ptr);
void __cdecl AbortCompiler(const char* format, ...);
void __cdecl PrintCompilerDiagnostic(int level, const char* format, ...);
void* __cdecl memset(void*, int, unsigned int);
void* __cdecl memcpy(void*, const void*, unsigned int);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(memset, memcpy, strcpy)
}

#ifdef SHINEMAP_V51
inline void* __cdecl operator new(unsigned int size) {
    void* p = AllocateCompilerMemory(size);
    memset(p, 0, size);
    return p;
}
inline void __cdecl operator delete(void* p) {
    FreeCompilerMemory(p);
}
#endif

template <class T>
struct TArray {
    T* data;
    int count;
    int capacity;

    TArray() {
        data = 0;
        count = capacity = 0;
    }

    ~TArray() { Free(); }

    void Free() {
        if (data) {
            FreeCompilerMemory(data);
            data = 0;
        }
        count = capacity = 0;
    }

    int Count() const { return count; }
    T& operator[](int index) { return data[index]; }
    void Realloc();
    void Shrink();
    void Grow(int additional_count);
    void Append(T item);
    int AddOne() {
        int index = count;
        Grow(1);
        return index;
    }
    void InitializeSized(int size) {
        data = 0;
        count = size;
        capacity = size;
        Realloc();
    }
};

#ifndef SMD_EXTERN_REALLOC
template <class T>
void TArray<T>::Realloc() {
    data = (T*)ReallocateCompilerMemory(data, capacity * (int)sizeof(T), "TArray");
}
#endif

template <class T>
void TArray<T>::Shrink() {
    if (count > 0) {
        if (capacity < count) {
            AbortCompiler(
                "Assert: ShineMap fatal error <%s>. Module: <%s>. Line: %d",
                "mnMax>=mnUse",
                "I:\\MyProj\\Engine3D\\Shine\\Utils\\SMap\\Models\\../sbsp/../Effectors/TArray.h",
                0x30);
        }
        if (capacity != count) {
            capacity = count;
            Realloc();
        }
    }
}

#ifndef SMD_EXTERN_GROW
template <class T>
void TArray<T>::Grow(int additional_count) {
    count += additional_count;
    if (count > capacity) {
        capacity = count + (count >> 2) + 0x20;
        data = (T*)ReallocateCompilerMemory(data, capacity * (int)sizeof(T), "TArray");
    }
}
#endif

template <class T>
void TArray<T>::Append(T item) {
    int index = count++;
    if (count > capacity) {
        capacity = count + (count >> 2) + 0x20;
        data = (T*)ReallocateCompilerMemory(data, capacity * (int)sizeof(T), "TArray");
    }
    data[index] = item;
}

typedef char CheckTArraySize[sizeof(TArray<int>) == 12 ? 1 : -1];

struct SmdVertex {
    float position[3];
    float normal[3];
    uint flags;
    uint pad;

    __forceinline SmdVertex() {}
    __forceinline SmdVertex(const SmdVertex& src) { *this = src; }
    __forceinline ~SmdVertex() {}
    __forceinline SmdVertex& operator=(const SmdVertex& src) {
        position[0] = src.position[0];
        position[1] = src.position[1];
        position[2] = src.position[2];
        normal[0] = src.normal[0];
        normal[1] = src.normal[1];
        normal[2] = src.normal[2];
        return *this;
    }
};

struct SmdTexCoord {
    float u, v;

    __forceinline SmdTexCoord() {}
    __forceinline SmdTexCoord(const SmdTexCoord& src) { *this = src; }
    __forceinline ~SmdTexCoord() {}
    __forceinline SmdTexCoord& operator=(const SmdTexCoord& src) {
        u = src.u;
        v = src.v;
        return *this;
    }
};

#ifdef SMD_EXTERN_APPEND
template <> void TArray<SmdVertex>::Append(SmdVertex item);
template <> void TArray<SmdTexCoord>::Append(SmdTexCoord item);
#endif

struct SmdFace {
    short vertices[3];
    short texcoords[3];
    uint flags;

    ~SmdFace() {}
};

struct SmdDepend {
    short vertices[4];
    uchar bones[4];
    short count;
};

#ifdef SMD_EXTERN_GROW
template <> void TArray<SmdDepend>::Grow(int additional_count);
#endif

struct SmdWeight {
    float weight;
    int vertex;
};

struct SmdJointInfluence {
    int child;
    int other_bone;
    int count;
    SmdWeight* weights;
};

struct SmdDependencyGroup {
    int count;
    int vertex;
    int bones[3];
    int vertices[3];
};

struct SmdRenderItem {
    short command;
};

struct SmdAlias {
    char name[64];
    int bone_index;
};

struct SmdAliasGroup {
    char name[64];
    TArray<int> bone_indices;
    float take_damage;
    int type;
};

struct CSmdBone;
struct CSmdBoneLink {
    CSmdBone* bone;
    short* source_index;
};

struct CSmdJoint {
    float position[3];
    int bone_index[2];
    TArray<SmdWeight> weights[2];
    uint endpoint_flags[2];
    ~CSmdJoint();
};

struct BakeEffector;

struct CSmdBone {
    int index;                              // +0x000
    char name[64];                          // +0x004
    float bounds_min[3];                    // +0x044
    float bounds_max[3];                    // +0x050
    float radius;                           // +0x05c
    float center[3];                        // +0x060
    float hierarchy_matrix[16];             // +0x06c
    float inverse_matrix[16];               // +0x0ac
    float render_matrix[16];                // +0x0ec
    float position[3];                      // +0x12c
    float rotation[3];                      // +0x138
    float pad_144[6];                       // +0x144
    short alias_index;                      // +0x15c
    short alias_group_index;                // +0x15e
    float raw_bounds_min[3];                // +0x160
    float raw_bounds_max[3];                // +0x16c
    float bounds2_min[3];                   // +0x178
    float bounds2_max[3];                   // +0x184
    float bind_matrix[16];                  // +0x190
    float base_translation[3];              // +0x1d0
    float base_rotation[3];                 // +0x1dc
    float pad_1e8[3];                       // +0x1e8
    uint transform_flags;                   // +0x1f4
    int pad_1f8[3];                         // +0x1f8
    float field_204;                        // +0x204
    uint flags;                             // +0x208
    int field_20c;                          // +0x20c
    int field_210;                          // +0x210
    int first_vertex;                       // +0x214
    int vertex_count;                       // +0x218
    TArray<SmdFace> faces;                  // +0x21c
    TArray<CSmdBoneLink*> parents;          // +0x228
    TArray<CSmdBoneLink*> children;         // +0x234
    int material_index;                     // +0x240
    BakeEffector* selected_material;        // +0x244
    TArray<BakeEffector*> materials;        // +0x248
    TArray<SmdRenderItem> render_items;     // +0x254
    int visibility_result;                  // +0x260
    int batch_index_count;                  // +0x264
    TArray<SmdJointInfluence> influences;   // +0x268
    TArray<SmdDependencyGroup> depend_groups; // +0x274
    int fog_volume_index;                   // +0x280

    CSmdBone(const char* label);
    ~CSmdBone();
};

struct CSmdBase {
    virtual ~CSmdBase();
#ifdef SHINEMAP_V51
    virtual void LoadModel(int a, int b, int c, int d);
#else
    virtual void LoadModel(int a, int b);
#endif
    char name[256];     // +0x004
    int type;           // +0x104
    int loaded;         // +0x108
    float bounds_min[3];// +0x10c
    float bounds_max[3];// +0x118
    int pad_124;        // +0x124

    CSmdBase(int t) {
        loaded = 0;
        type = t;
    }
};

struct CSmdModel : CSmdBase {
    TArray<SmdVertex> vertices;             // +0x128
    TArray<SmdTexCoord> texcoords;          // +0x134
    TArray<CSmdBone*> bones;                // +0x140
    TArray<CSmdJoint*> joints;              // +0x14c
    TArray<SmdDepend> depends;              // +0x158
    CSmdBoneLink* root;                     // +0x164
    float scale;                            // +0x168
    BakeEffector* default_effector;         // +0x16c
    BakeEffector* active_effector;          // +0x170
    TArray<SmdAlias> aliases;               // +0x174
    TArray<SmdAliasGroup*> alias_groups;    // +0x180

    CSmdModel();
    virtual ~CSmdModel();
    void BindSmdModelSkin(uint skinIndex);
#ifdef SHINEMAP_V51
    void ParseSmdModelArchive(float scale);
#endif
};

typedef char CheckSmdVertex[sizeof(SmdVertex) == 32 ? 1 : -1];
typedef char CheckSmdTexCoord[sizeof(SmdTexCoord) == 8 ? 1 : -1];
typedef char CheckSmdFace[sizeof(SmdFace) == 16 ? 1 : -1];
typedef char CheckSmdDepend[sizeof(SmdDepend) == 14 ? 1 : -1];
typedef char CheckSmdWeight[sizeof(SmdWeight) == 8 ? 1 : -1];
typedef char CheckSmdInfluence[sizeof(SmdJointInfluence) == 16 ? 1 : -1];
typedef char CheckSmdDepGroup[sizeof(SmdDependencyGroup) == 32 ? 1 : -1];
typedef char CheckSmdAlias[sizeof(SmdAlias) == 68 ? 1 : -1];
typedef char CheckSmdAliasGroup[sizeof(SmdAliasGroup) == 84 ? 1 : -1];
typedef char CheckSmdBoneLink[sizeof(CSmdBoneLink) == 8 ? 1 : -1];
typedef char CheckSmdJoint[sizeof(CSmdJoint) == 52 ? 1 : -1];
typedef char CheckSmdBone[sizeof(CSmdBone) == 0x284 ? 1 : -1];
typedef char CheckSmdBase[sizeof(CSmdBase) == 0x128 ? 1 : -1];
typedef char CheckSmdModel[sizeof(CSmdModel) == 0x18c ? 1 : -1];

// Disk format structs (shared with RendOGL's ogl_smd_load.h)
struct SmdDiskInfo {
    char name[64];
    int version;
    short vertices, texcoords, bones, faces, children, parents;
    short weights, unknown_52, joints, depends;
    uint commands;
    char material[64];
    short root_child, unknown_9e;
    float scale;
};
struct SmdDiskExtendedInfo : SmdDiskInfo {
    short bone_effectors, effector_names;
};
struct SmdDiskVertex {
    float position[3], normal[3];
    float unknown_18[3];
    uint flags;
};
struct SmdDiskWeight {
    short vertex, unknown;
    float weight;
};
struct SmdDiskJoint {
    float position[3];
    uchar bone[2];
    short first[2], count[2], unknown;
    uint flags[2];
};
struct SmdDiskFace {
    ushort vertices[3], texcoords[3];
    uint flags;
};
struct SmdDiskTexCoord {
    float u, v;
};
struct SmdDiskDepend {
    short count, vertices[4];
    uchar bones[4];
};
struct SmdDiskBoneBase {
    char name[64];
    float offset[3];
    uchar pad_4c[0x24];
    float mins[3], maxs[3];
    float raw_mins[3], raw_maxs[3];
    float bounds2_min[3], bounds2_max[3];
    int field_b8;
    uint flags;
};
struct SmdDiskBone11c : SmdDiskBoneBase {
    short face_count, first_face, parent_count, first_parent, child_count, first_child;
    short first_vertex, vertex_count, command_count, field_d2;
    int first_command;
    uint transform_flags;
    float matrix[16];
};
struct SmdDiskBone124 : SmdDiskBone11c {
    int effect_count, first_effect;
};
struct SmdDiskBone144 : SmdDiskBoneBase {
    uchar pad_c0[4];
    short face_count;
    uchar pad_c6[6];
    short first_face;
    uchar pad_ce[6];
    short parent_count, first_parent, child_count, first_child;
    short first_vertex, vertex_count, command_count;
    uchar pad_e2[6];
    int first_command;
    uchar pad_ec[12];
    uint transform_flags;
    float matrix[16];
    int effect_count, first_effect;
};
typedef char SmdDiskName[64];
typedef char CheckSmdDiskInfo[sizeof(SmdDiskInfo) == 164 ? 1 : -1];
typedef char CheckSmdDiskExtended[sizeof(SmdDiskExtendedInfo) == 168 ? 1 : -1];
typedef char CheckSmdDiskVertex[sizeof(SmdDiskVertex) == 40 ? 1 : -1];
typedef char CheckSmdDiskWeight[sizeof(SmdDiskWeight) == 8 ? 1 : -1];
typedef char CheckSmdDiskJoint[sizeof(SmdDiskJoint) == 32 ? 1 : -1];
typedef char CheckSmdDiskFace[sizeof(SmdDiskFace) == 16 ? 1 : -1];
typedef char CheckSmdDiskDepend[sizeof(SmdDiskDepend) == 14 ? 1 : -1];
typedef char CheckSmdDiskBone11c[sizeof(SmdDiskBone11c) == 0x11c ? 1 : -1];
typedef char CheckSmdDiskBone124[sizeof(SmdDiskBone124) == 0x124 ? 1 : -1];
typedef char CheckSmdDiskBone144[sizeof(SmdDiskBone144) == 0x144 ? 1 : -1];

#endif
