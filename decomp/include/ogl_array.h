#ifndef SHINE_DECOMP_OGL_ARRAY_H
#define SHINE_DECOMP_OGL_ARRAY_H

#include "ogl_runtime.h"

template <class T>
struct OGLTArray {
    T* data;
    int count;
    int capacity;

    OGLTArray() {
        data = 0;
        count = capacity = 0;
    }

    void InitializeSized(int size);

    ~OGLTArray() { Free(); }

    void Free() {
        if (data) {
            g_ppMemory_allocator->free_allocation(data);
            data = 0;
        }
        count = capacity = 0;
    }

    int Count() const { return count; }
    T& operator[](int index) { return data[index]; }
    void Shrink();
    void Realloc();
    void Grow(int additional_count);
    void Append(T item);
    int AddOne() {
        int index = count;
        Grow(1);
        return index;
    }
};

static inline void* ReallocateMemory(void* ptr, int size, const char* tag) {
    return g_ppMemory_allocator->reallocate(ptr, size, tag);
}

template <class T>
void OGLTArray<T>::Realloc() {
    data = (T*)ReallocateMemory(data, capacity * (int)sizeof(T), "TArray");
}

template <class T>
void OGLTArray<T>::InitializeSized(int size) {
    data = 0;
    count = size;
    capacity = size;
    int bytes = count * sizeof(T);
    data = (T*)g_ppMemory_allocator->reallocate(data, bytes, "TArray");
}

template <class T>
void OGLTArray<T>::Shrink() {
    if (count > 0) {
        if (capacity < count) {
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
                "mnMax>=mnUse",
                "..\\..\\Shared/TArray.h",
                0x30);
        }
        if (capacity != count) {
            capacity = count;
            data = (T*)ReallocateMemory(data, capacity * (int)sizeof(T), "TArray");
        }
    }
}

template <class T>
void OGLTArray<T>::Grow(int additional_count) {
    count += additional_count;
    if (count > capacity) {
        capacity = count + (count >> 2) + 0x20;
        data = (T*)ReallocateMemory(data, capacity * (int)sizeof(T), "TArray");
    }
}

template <class T>
void OGLTArray<T>::Append(T item) {
    int index = count++;
    if (count > capacity) {
        capacity = count + (count >> 2) + 0x20;
        data = (T*)ReallocateMemory(data, capacity * (int)sizeof(T), "TArray");
    }
    data[index] = item;
}

typedef char OGLTArray_size_check[(sizeof(OGLTArray<int>) == 12) ? 1 : -1];

#endif
