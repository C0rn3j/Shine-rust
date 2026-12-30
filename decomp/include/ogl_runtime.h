#ifndef SHINE_DECOMP_OGL_RUNTIME_H
#define SHINE_DECOMP_OGL_RUNTIME_H

#include "ogl_types.h"

struct OGLAllocator {
    virtual void* allocate(uint size, const char* tag);
    virtual void* reallocate(void* ptr, int size, const char* tag);
    virtual void free_allocation(void* ptr);
};

struct OGLRuntimeImports {
    void* reserved[14];
    void (__cdecl *print)(void*, const char*, ...);
    void (__cdecl *log)(void*, int, const char*, ...);
    void (__cdecl *fatal)(void*, const char*, ...);
    void (__cdecl *unwind)(void*, const char*, ...);
};

struct OGLRuntimeEngine {
    OGLRuntimeImports* methods;
};

extern "C" {
extern OGLAllocator* g_ppMemory_allocator;
extern OGLRuntimeEngine* g_pEngine_import;
}

void* __cdecl operator new(uint size);
void __cdecl operator delete(void* ptr);
void* __cdecl operator new[](uint size);
void __cdecl operator delete[](void* ptr);

// VC6 emits two catch handlers after each protected routine. The first
// throws a char* by value; the second logs the frame and rethrows.
#define OGL_CATCH(frame) \
    catch (char* message) { throw message; } \
    catch (...) { \
        g_pEngine_import->methods->unwind(g_pEngine_import, "%s", frame); \
        throw; \
    }

#endif
