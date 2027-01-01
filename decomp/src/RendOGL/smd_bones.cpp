#include "ogl_smd.h"

extern "C" {
__declspec(dllimport) int __cdecl toupper(int);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
uint __cdecl strlen(const char*);
#pragma intrinsic(strlen)

void __cdecl ExtractMatrix4x4AffineColumnsSmd(float* out, const float* matrix) {
    out[0] = matrix[12];
    out[1] = matrix[13];
    out[2] = matrix[14];
    out[3] = matrix[0];
    out[4] = matrix[1];
    out[5] = matrix[2];
    out[6] = matrix[4];
    out[7] = matrix[5];
    out[8] = matrix[6];
    out[9] = matrix[8];
    out[10] = matrix[9];
    out[11] = matrix[10];
}
}

OGLSmdBone* OGLSmdModel::FindSmdBoneByBaseName(char* base_name) {
    char prefix[64];
    for (int i = 0; i < bones.count; ++i) {
        OGLSmdBone* bone = bones[i];
        char* text = bone->name;
        for (uint j = 0; j < strlen(text); ++j) {
            prefix[j] = text[j];
            if (prefix[j] == '+' || prefix[j] == '-') break;
        }
        prefix[j] = 0;
        int first = prefix[0];
        prefix[0] = (char)toupper(first);
        if (!_stricmp(prefix, base_name)) return bone;
    }
    return 0;
}
