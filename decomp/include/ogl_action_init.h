#ifndef SHINE_DECOMP_OGL_ACTION_INIT_H
#define SHINE_DECOMP_OGL_ACTION_INIT_H

#include "ogl_animation.h"

extern "C" char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)

inline OGLSmdAction::OGLSmdAction(const char* action_name) {
    strcpy(name, action_name);
    flags = 0;
}

static inline char* AllocateParameterText(uint bytes) {
    if (!bytes) return 0;
    return (char*)g_ppMemory_allocator->allocate(bytes, "malloc");
}

#endif
