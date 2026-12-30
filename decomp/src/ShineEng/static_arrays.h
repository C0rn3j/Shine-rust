#ifndef SHINE_DECOMP_STATIC_ARRAYS_H
#define SHINE_DECOMP_STATIC_ARRAYS_H

// Only the third allocator method is used during static array destruction.
struct ShineAllocator {
    virtual void* Allocate(int, unsigned int) = 0;
    virtual void* Reallocate(void*, unsigned int, unsigned int) = 0;
    virtual void Free(void*) = 0;
};
extern ShineAllocator* g_pMemoryAllocator;

struct ShineArray {
    void* data;
    int count, capacity;

    ShineArray() {
        data = 0;
        count = capacity = 0;
    }

    ~ShineArray() {
        if (data) {
            g_pMemoryAllocator->Free(data);
            data = 0;
        }
        count = capacity = 0;
    }
};

struct CLightStyle {
    void* fadeOwner;
    ShineArray frames;
    float currentRgba[4];
};

// The array iterators at 1000a540 and 1014cee0 supply the strides and counts.
struct ResourceCacheSlot {
    unsigned char header[0x40c];
    ShineArray entries;
    int state[2];
};

struct NameTable {
    static ShineArray entries, freeList;
};
struct StringTable {
    static ShineArray entries;
};
struct Localization {
    static ShineArray overrides;
};

typedef char CheckArray[sizeof(ShineArray) == 12 ? 1 : -1];
typedef char CheckLightStyle[sizeof(CLightStyle) == 32 ? 1 : -1];
typedef char CheckResourceSlot[sizeof(ResourceCacheSlot) == 0x420 ? 1 : -1];

#endif
