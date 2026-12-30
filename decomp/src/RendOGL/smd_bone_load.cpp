#pragma inline_depth(2)
#include "ogl_smd_load.h"
#include "ogl_renderer.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
int __cdecl ExtractMatrixTransformComponents(float*, float*, float*, float*, float*);
void* __cdecl memset(void*, int, uint);
void* __cdecl memcpy(void*, const void*, uint);
char* __cdecl strcpy(char*, const char*);
double __cdecl fabs(double);
double __cdecl sqrt(double);
#pragma intrinsic(memset, memcpy, strcpy, fabs, sqrt)
}

inline OGLSmdBone::OGLSmdBone(const char* label) {
    strcpy(name, label);
    nAlias_group_index = field_144 = -1;
    bounds_min[0] = bounds_min[1] = bounds_min[2] = 0;
    bounds_max[0] = bounds_max[1] = bounds_max[2] = 0;
    position[0] = position[1] = position[2] = 0;
    rotation[0] = rotation[1] = rotation[2] = 0;
    base_rotation[0] = base_rotation[1] = base_rotation[2] = 0;
    memset(bind_matrix, 0, sizeof(bind_matrix));
    bind_matrix[0] = bind_matrix[5] = bind_matrix[10] = bind_matrix[15] = 1;
    transform_flags = 0;
    selected_material = 0;
    material_index = 0;
    shadow = mesh = 0;
    visibility_result = pose_generation = 0;
}

static __forceinline void AppendMaterial(OGLTArray<OGLEffector*>& list, OGLEffector* p) {
    list.Append(p);
}

template<class T>
static __forceinline void LoadBoneEffects(OGLSmdBone* bone, T* src) {
    int count = src->effect_count;
    uchar* indices = DAT_2017eaf8 + src->first_effect;
    if (indices) {
        for (int i = 0; i < count; ++i) {
            char* name = DAT_2017eaf4[indices[i]];
            OGLEffector* effect;
            if (bone->vertex_count) effect = g_pRenderer->FindOrCreateEffectorVirtual(name, -1, 5, 0);
            else effect = g_pRenderer->FindOrCreateEffectorVirtual(name, -1, 4, 0);
            AppendMaterial(bone->materials, effect);
        }
    }
}

static __forceinline void AppendBoneFace(OGLTArray<OGLSmdFace>& faces, OGLSmdFace face) {
    faces[faces.AddOne()] = face;
}

template<class T>
static __forceinline void AddItem(OGLTArray<T>& array, T item) {
    array[array.AddOne()] = item;
}

template<class T>
static __forceinline void ReallocArray(OGLTArray<T>& list) { list.Realloc(); }

static __forceinline void InitCommands(OGLTArray<OGLSmdRenderItem>& array, int count) {
    array.data = 0;
    array.count = count;
    array.capacity = count;
    ReallocArray(array);
}

static __forceinline void AddBone(OGLTArray<OGLSmdBone*>& array, OGLSmdBone* bone) {
    int index = array.count++;
    if (array.count > array.capacity) {
        array.capacity = array.count + (array.count >> 2) + 32;
        ReallocArray(array);
    }
    array[index] = bone;
}

static __forceinline void SumBounds(float* dst, float* a, float* b) {
    float x = b[0];
    dst[0] = x + a[0];
    dst[1] = a[1] + b[1];
    dst[2] = a[2] + b[2];
}

// Keep each loop directly in its member function. VC6 leaves an extra call
// and a separate exception frame when the complete loader is a template.
void OGLSmdModel::LoadSmdBonesRecord11c() {
#define SMD_BONE_LAYOUT 0x11c
#include "ogl_smd_bones.inc"
#undef SMD_BONE_LAYOUT
}

void OGLSmdModel::LoadSmdBonesRecord124() {
#define SMD_BONE_LAYOUT 0x124
#include "ogl_smd_bones.inc"
#undef SMD_BONE_LAYOUT
}

void OGLSmdModel::LoadSmdBonesRecord144() {
#define SMD_BONE_LAYOUT 0x144
#include "ogl_smd_bones.inc"
#undef SMD_BONE_LAYOUT
}
