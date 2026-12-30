#ifndef SHINE_ENGINE_MEMORY_POOL_H
#define SHINE_ENGINE_MEMORY_POOL_H

#include "static_arrays.h"

struct PoolInfo;
struct PoolTable {
    PoolInfo* available;
    PoolInfo* exhausted;
    unsigned blockSize;
};

struct FreeBlock {
    FreeBlock* next;
    unsigned blocks;
};

// The high two address bytes select a metadata page and a record within it.
struct PoolInfo {
    unsigned bytes, committed, taken;
    void* memory;
    PoolTable* table;
    FreeBlock* first;
    PoolInfo* next;
    PoolInfo** prevLink;

    void Link(PoolInfo*& head) {
        if (head)
            head->prevLink = &next;
        next = head;
        prevLink = &head;
        head = this;
    }

    void Unlink() {
        if (next)
            next->prevLink = prevLink;
        *prevLink = next;
    }
};

struct MemoryPoolBase : ShineAllocator {
    PoolTable tables[49], large;
    PoolInfo* indirect[256];
    PoolTable* sizeToTable[32769];
    int initialized;
    int osBytes, peakOsBytes, usedBytes, peakUsedBytes;
    int currentAllocs, totalAllocs, field2067c, field20680, field20684;
    unsigned pageSize;

    MemoryPoolBase() {
        g_pMemoryAllocator = this;
        initialized = 0;
        osBytes = 0;
        peakOsBytes = 0;
        usedBytes = 0;
        peakUsedBytes = 0;
        currentAllocs = 0;
        totalAllocs = 0;
        field20680 = 0;
        field20684 = 0;
    }
};

struct CMemoryPool : MemoryPoolBase {
    virtual void* Allocate(unsigned int, unsigned int);
    virtual void* Reallocate(void*, unsigned int, unsigned int);
    virtual void Free(void*);
    virtual void DumpStatus();
    virtual void VerifyFreeList();
    virtual unsigned GetAllocationSize(unsigned int);
    virtual void Initialize();
    virtual void Shutdown();

    void OutOfMemory();
    PoolInfo* CreateIndirect();

    CMemoryPool() {
        Initialize();
    }
};

typedef char CheckPoolInfo[sizeof(PoolInfo) == 32 ? 1 : -1];
typedef char CheckMemoryPool[sizeof(CMemoryPool) == 0x2068c ? 1 : -1];

#endif
