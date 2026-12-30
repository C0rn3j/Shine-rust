#include "ogl_runtime.h"

// 0x20001000
void* __cdecl operator new(uint size) {
    try {
        if (!size) return 0;
        return g_ppMemory_allocator->allocate(size, "new");
    } OGL_CATCH("new")
}

// 0x200048c0 and 0x20004a90: the array operators have distinct EH frames
// even though they share the scalar allocator and tags.
void __cdecl operator delete[](void* ptr) {
    try {
        if (ptr) g_ppMemory_allocator->free_allocation(ptr);
    } OGL_CATCH("delete")
}

void* __cdecl operator new[](uint size) {
    try {
        if (!size) return 0;
        return g_ppMemory_allocator->allocate(size, "new");
    } OGL_CATCH("new")
}

// 0x200010a0
void __cdecl operator delete(void* ptr) {
    try {
        if (ptr) g_ppMemory_allocator->free_allocation(ptr);
    } OGL_CATCH("delete")
}
