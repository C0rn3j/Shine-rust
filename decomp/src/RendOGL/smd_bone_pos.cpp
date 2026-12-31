#include "ogl_smd.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char* a, const char* b);
void __cdecl MultiplyMatrix4x4(float*, float*, float*);
void* __cdecl memset(void*, int, uint);
double __cdecl sin(double);
double __cdecl cos(double);
#pragma intrinsic(sin, cos, memset)

extern float g_aEntity_world_matrix[16];
extern int g_nApply_entity_world_matrix;
extern int g_nUpdate_bone_matrices;
}

static inline void MatrixIdentity(float* m) {
    memset(m, 0, 64);
    m[0] = m[5] = m[10] = m[15] = 1.0f;
}

static inline void MultiplyMatrix4x4TranslationSmd(float* matrix, const float* translation) {
    float m[16];
    memset(m, 0, sizeof(m));
    m[0] = m[5] = m[10] = m[15] = 1;
    m[12] = translation[0];
    m[13] = translation[1];
    m[14] = translation[2];
    MultiplyMatrix4x4(matrix, m, matrix);
}

static inline void MultiplyMatrix4x4RotateX_Smd(float* matrix, float angle) {
    float m[16];
    angle *= 3.14159265f;
    angle /= 180.f;
    memset(m, 0, sizeof(m));
    float c = (float)cos(angle), s = (float)sin(angle);
    m[0] = m[15] = 1;
    m[5] = c;
    m[6] = s;
    m[9] = -s;
    m[10] = c;
    MultiplyMatrix4x4(matrix, m, matrix);
}

static inline void MultiplyMatrix4x4RotateY_Smd(float* matrix, float angle) {
    float m[16];
    angle *= 3.14159265f;
    angle /= 180.f;
    memset(m, 0, sizeof(m));
    float c = (float)cos(angle), s = (float)sin(angle);
    m[5] = m[15] = 1;
    m[0] = c;
    m[2] = -s;
    m[8] = s;
    m[10] = c;
    MultiplyMatrix4x4(matrix, m, matrix);
}

static inline void MultiplyMatrix4x4RotateZ_Smd(float* matrix, float angle) {
    float m[16];
    angle *= 3.14159265f;
    angle /= 180.f;
    memset(m, 0, sizeof(m));
    float c = (float)cos(angle), s = (float)sin(angle);
    m[10] = m[15] = 1;
    m[0] = c;
    m[1] = s;
    m[4] = -s;
    m[5] = c;
    MultiplyMatrix4x4(matrix, m, matrix);
}

struct OGLEntityBonePosRef {
    uchar pad_000[0x160];
    float origin[3];    // +0x160
    uchar pad_16c[0x24];
    float yaw;          // +0x190
    float pitch;        // +0x194
    float roll;         // +0x198
};

void OGLSmdModel::GetSmdBoneWorldPosition(int entity_ptr, char* bone_name, float* out_pos) {
    if (!bone_name || !*bone_name)
        return;

    OGLSmdBone* bone = 0;
    for (int i = 0; i < aliases.count; i++) {
        if (!_stricmp(aliases[i].name, bone_name)) {
            bone = bones[aliases[i].bone_index];
            break;
        }
    }
    if (!bone)
        return;

    OGLEntityBonePosRef* entity = (OGLEntityBonePosRef*)entity_ptr;
    MatrixIdentity(g_aEntity_world_matrix);
    MultiplyMatrix4x4TranslationSmd(g_aEntity_world_matrix, entity->origin);
    if (entity->pitch != 0.0f)
        MultiplyMatrix4x4RotateZ_Smd(g_aEntity_world_matrix, entity->pitch);
    if (entity->yaw != 0.0f)
        MultiplyMatrix4x4RotateY_Smd(g_aEntity_world_matrix, entity->yaw);
    if (entity->roll != 0.0f)
        MultiplyMatrix4x4RotateX_Smd(g_aEntity_world_matrix, entity->roll);

    g_nApply_entity_world_matrix = 0;
    g_nUpdate_bone_matrices = 1;
    float identity[16];
    MatrixIdentity(identity);
    UpdateSmdBoneHierarchyTransforms(root, identity);

    out_pos[0] = bone->render_matrix[12];
    out_pos[1] = bone->render_matrix[13];
    out_pos[2] = bone->render_matrix[14];
}
