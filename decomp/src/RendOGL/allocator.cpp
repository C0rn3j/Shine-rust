#include "ogl_runtime.h"

// 0x20001000
void* __cdecl RendererAllocIfNonzero(uint size) {
    try {
        if (!size) return 0;
        return g_ppMemory_allocator->allocate(size, "new");
    } OGL_CATCH("new")
}

// 0x200048c0 and 0x20004a90: the procedure allocator has a distinct pair
// of EH frames, even though its allocator and tags are the same.
extern "C" void __cdecl FreeProcedurePixelsIfNonNull(void* ptr) {
    try {
        if (ptr) g_ppMemory_allocator->free_allocation(ptr);
    } OGL_CATCH("delete")
}

extern "C" void* __cdecl AllocateProcedurePixelsIfNonzero(uint size) {
    try {
        if (!size) return 0;
        return g_ppMemory_allocator->allocate(size, "new");
    } OGL_CATCH("new")
}

// 0x200010a0
void __cdecl RendererFreeIfNonNull(void* ptr) {
    try {
        if (ptr) g_ppMemory_allocator->free_allocation(ptr);
    } OGL_CATCH("delete")
}
