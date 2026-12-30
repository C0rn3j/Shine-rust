#include "static_arrays.h"
#include "pointer_array.h"

extern "C" __declspec(dllimport) void* __cdecl memmove(void*, const void*, unsigned int);

static inline void* Allocate(int bytes) {
    if (!bytes)
        return 0;
    return g_pMemoryAllocator->Allocate(bytes, (unsigned int)"malloc");
}

static inline void* Reallocate(void* data, unsigned int bytes) {
    return g_pMemoryAllocator->Reallocate(data, bytes, (unsigned int)"realloc");
}

CPointerArray::CPointerArray(int initialCapacity, int growSize) {
    capacity = initialCapacity;
    items = (void**)Allocate(capacity * sizeof(void*));
    count = 0;
    quantum = growSize;
}

CPointerArray::~CPointerArray() {
    ClearElements();
    if (items)
        g_pMemoryAllocator->Free(items);
}

void CPointerArray::ClearElements() {
    for (int i = 0; i < count; ++i)
        FreeElement(items[i]);
    Resize(0);
}

void CPointerArray::Resize(int newCount) {
    count = newCount;
    if (count > capacity || (capacity > quantum && count < capacity - quantum)) {
        int newCapacity = ((count + quantum - 1) / quantum) * quantum;
        items = (void**)Reallocate(items, newCapacity * sizeof(void*));
        capacity = newCapacity;
    }
}

void CPointerArray::FreeElement(void*) {}

int CPointerArray::RemoveAt(int index) {
    int newCount = count - 1;
    // The original checks only the upper bound.
    if (index < count) {
        FreeElement(items[index]);
        memmove(items + index, items + index + 1, (newCount - index) * sizeof(void*));
        Resize(newCount);
        return 1;
    }
    return 0;
}
