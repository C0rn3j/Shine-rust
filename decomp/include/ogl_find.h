#ifndef SHINE_DECOMP_OGL_FIND_H
#define SHINE_DECOMP_OGL_FIND_H

#include "ogl_types.h"

struct OGLFindData {
    uint attributes, created, accessed, modified, size;
    char name[260];
};
typedef char CheckFindData[sizeof(OGLFindData) == 280 ? 1 : -1];

extern "C" {
__declspec(dllimport) long __cdecl _findfirst(const char*, OGLFindData*);
__declspec(dllimport) int __cdecl _findnext(long, OGLFindData*);
__declspec(dllimport) int __cdecl _findclose(long);
void __cdecl CopyPathWithBackslashes(char*, const char*);
}

#endif
