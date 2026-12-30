#ifndef SHINE_DECOMP_OGL_TAGGED_NEW_H
#define SHINE_DECOMP_OGL_TAGGED_NEW_H

#include "ogl_runtime.h"

extern "C" void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)

inline void* __cdecl operator new(uint size, const char* tag) {
    void* memory = g_ppMemory_allocator->allocate(size, tag);
    memset(memory, 0, size);
    return memory;
}

#endif
