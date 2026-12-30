#include "guard.h"
#include "static_arrays.h"

void __cdecl operator delete(void* ptr) {
    SHINE_GUARD("delete") {
        if (ptr)
            g_pMemoryAllocator->Free(ptr);
    } SHINE_UNGUARD
}

void* __cdecl operator new(unsigned size) {
    SHINE_GUARD("new") {
        if (!size)
            return 0;
        return g_pMemoryAllocator->Allocate(size, (unsigned)"new");
    } SHINE_UNGUARD
}

void* __cdecl operator new(unsigned size, const char* tag) {
    SHINE_GUARD("new") {
        if (!size)
            return 0;
        return g_pMemoryAllocator->Allocate(size, (unsigned)tag);
    } SHINE_UNGUARD
}

extern "C" void __cdecl EngineFreeIfNonNull(void* ptr) {
    SHINE_GUARD("delete") {
        if (ptr)
            g_pMemoryAllocator->Free(ptr);
    } SHINE_UNGUARD
}

// Separate allocator wrapper used by the AVI code.
extern "C" void* __cdecl AllocateAviObject(unsigned size) {
    SHINE_GUARD("new") {
        if (!size)
            return 0;
        return g_pMemoryAllocator->Allocate(size, (unsigned)"new");
    } SHINE_UNGUARD
}
