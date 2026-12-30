#ifndef SHINE_DECOMP_OGL_RUNTIME_H
#define SHINE_DECOMP_OGL_RUNTIME_H

#include "ogl_types.h"

struct OGLAllocator {
    virtual void* allocate(uint size, const char* tag);
    virtual void* reallocate(void* ptr, int size, const char* tag);
    virtual void free_allocation(void* ptr);
    virtual void Slot0c();
    virtual void Slot10();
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

struct OGLEngineMaterial {
    int index;
    char name[64];
    int type, foot_sound, right_foot_sound, hit_sound, explode_sound, ambient_sound;
    float friction;
    int unknown_60;
};
typedef char CheckEngineMaterial[sizeof(OGLEngineMaterial) == 100 ? 1 : -1];
typedef OGLEngineMaterial* (__cdecl *OGLFindMaterial)(char*, int);
typedef int (__cdecl *OGLLoadSound)(char*, int);

struct OGLFileSystem {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Slot0c();
    virtual void Slot10();
    virtual void Slot14();
    virtual void ResolvePath(const char*, const char*, char*);
};

extern "C" {
extern OGLAllocator* g_ppMemory_allocator;
extern OGLRuntimeEngine* g_pEngine_import;
extern OGLFileSystem* g_pEngine_filesystem;
extern OGLFindMaterial g_pfnEngine_find_or_create_material;
extern OGLLoadSound g_pfnEngine_register_and_load_sound;
extern char* g_szCommon_effectors_path[2];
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
