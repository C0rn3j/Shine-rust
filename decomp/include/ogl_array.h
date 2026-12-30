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
};

typedef char OGLTArray_size_check[(sizeof(OGLTArray<int>) == 12) ? 1 : -1];

#endif
