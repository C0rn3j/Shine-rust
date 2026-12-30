#include "guard.h"
#include "memory_pool.h"

struct SystemInfo {
    unsigned processor, pageSize;
    void *minAddress, *maxAddress;
    unsigned activeMask, processorCount, processorType, allocationGranularity;
    unsigned short level, revision;
};

extern "C" {
__declspec(dllimport) void __stdcall GetSystemInfo(SystemInfo*);
__declspec(dllimport) void* __stdcall VirtualAlloc(void*, unsigned, unsigned, unsigned);
__declspec(dllimport) int __stdcall VirtualFree(void*, unsigned, unsigned);
}

enum { MEM_COMMIT = 0x1000, MEM_RELEASE = 0x8000, PAGE_READWRITE = 4 };

// Assertion text and line numbers appear in the engine's fatal diagnostics.
#define POOL_CHECK(condition, text, line)                                      \
    if (!(condition))                                                         \
        g_pEngineHost->ErrorFormatted(                                        \
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", text,   \
            "..\\ShineDll\\../Shared/Malloc/MallocWindows.h", line)

static inline int MaxCount(int a, int b) {
    return a >= b ? a : b;
}

void* CMemoryPool::Allocate(unsigned size, unsigned) {
    SHINE_GUARD("CMallocWindows::Malloc") {
        POOL_CHECK(initialized, "MemInit", 106);
        ++currentAllocs;
        ++totalAllocs;
        FreeBlock* memory;
        if (size < 32769) {
            PoolTable* table = sizeToTable[size];
            POOL_CHECK(size <= table->blockSize, "Size<=Table->BlockSize", 115);
            PoolInfo* pool = table->available;
            if (!pool) {
                unsigned blocks = 65536 / table->blockSize;
                unsigned bytes = blocks * table->blockSize;
                POOL_CHECK(blocks >= 1, "Blocks>=1", 122);
                POOL_CHECK(blocks * table->blockSize <= bytes, "Blocks*Table->BlockSize<=Bytes", 123);
                memory = (FreeBlock*)VirtualAlloc(0, bytes, MEM_COMMIT, PAGE_READWRITE);
                if (!memory)
                    OutOfMemory();
                PoolInfo*& page = indirect[(unsigned)memory >> 24];
                if (!page)
                    page = CreateIndirect();
                pool = &page[((unsigned)memory >> 16) & 255];
                pool->Link(table->available);
                pool->memory = memory;
                pool->bytes = bytes;
                pool->committed = (bytes + pageSize - 1) & ~(pageSize - 1);
                osBytes += pool->committed;
                peakOsBytes = MaxCount(peakOsBytes, osBytes);
                pool->table = table;
                pool->taken = 0;
                pool->first = memory;
                memory->blocks = blocks;
                memory->next = 0;
            }
            ++pool->taken;
            POOL_CHECK(pool->first, "Pool->FirstMem", 153);
            POOL_CHECK(pool->first->blocks > 0, "Pool->FirstMem->Blocks>0", 154);
            --pool->first->blocks;
            memory = (FreeBlock*)((char*)pool->first + pool->first->blocks * table->blockSize);
            if (!pool->first->blocks) {
                pool->first = pool->first->next;
                if (!pool->first) {
                    pool->Unlink();
                    pool->Link(table->exhausted);
                }
            }
            usedBytes += table->blockSize;
            peakUsedBytes = MaxCount(peakUsedBytes, usedBytes);
        } else {
            unsigned bytes = (size + pageSize - 1) & ~(pageSize - 1);
            memory = (FreeBlock*)VirtualAlloc(0, bytes, MEM_COMMIT, PAGE_READWRITE);
            if (!memory)
                OutOfMemory();
            POOL_CHECK(!((unsigned)memory & 65535), "!((SIZE_T)Free&65535)", 175);
            PoolInfo*& page = indirect[(unsigned)memory >> 24];
            if (!page)
                page = CreateIndirect();
            PoolInfo* pool = &page[((unsigned)memory >> 16) & 255];
            pool->memory = memory;
            pool->bytes = size;
            pool->committed = bytes;
            pool->table = &large;
            osBytes += bytes;
            peakOsBytes = MaxCount(peakOsBytes, osBytes);
            usedBytes += size;
            peakUsedBytes = MaxCount(peakUsedBytes, usedBytes);
        }
        return memory;
    } SHINE_UNGUARD
}

void CMemoryPool::OutOfMemory() {
    SHINE_GUARD("OutOfMemory") {
        g_pEngineHost->ErrorFormatted("OutOfMemory");
    } SHINE_UNGUARD
}

PoolInfo* CMemoryPool::CreateIndirect() {
    SHINE_GUARD("CMallocWindows::CreateIndirect") {
        PoolInfo* page = (PoolInfo*)VirtualAlloc(0, 256 * sizeof(PoolInfo), MEM_COMMIT, PAGE_READWRITE);
        if (!page)
            OutOfMemory();
        return page;
    } SHINE_UNGUARD
}

static inline void CopyAllocation(void* dest, void* src, int size) {
    if (!(((unsigned)dest | (unsigned)src | size) & 3)) {
        size >>= 2;
        for (int i = 0; i < size; ++i)
            ((int*)dest)[i] = ((int*)src)[i];
    } else {
        for (int i = 0; i < size; ++i)
            ((char*)dest)[i] = ((char*)src)[i];
    }
}

void* CMemoryPool::Reallocate(void* ptr, unsigned size, unsigned tag) {
    SHINE_GUARD("CMallocWindows::Realloc") {
        POOL_CHECK(initialized, "MemInit", 198);
        void* result = ptr;
        if (ptr && size) {
            POOL_CHECK(initialized, "MemInit", 204);
            PoolInfo* pool = &indirect[(unsigned)ptr >> 24][((unsigned)ptr >> 16) & 255];
            if (pool->table != &large) {
                if (size > pool->table->blockSize || sizeToTable[size] != pool->table) {
                    result = Allocate(size, tag);
                    CopyAllocation(result, ptr, size <= pool->table->blockSize ? size : pool->table->blockSize);
                    Free(ptr);
                }
            } else {
                POOL_CHECK(!((unsigned)ptr & 65535), "!((INT)Ptr&65535)", 219);
                if (size > pool->committed) {
                    result = Allocate(size, tag);
                    CopyAllocation(result, ptr, size <= pool->bytes ? size : pool->bytes);
                    Free(ptr);
                } else {
                    pool->bytes = size;
                }
            }
        } else if (size) {
            result = Allocate(size, tag);
        } else {
            if (ptr)
                Free(ptr);
            result = 0;
        }
        return result;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s", functionName);
        g_pEngineHost->ReportContext("%08X %i %s", ptr, size, tag);
        throw;
    }
}

void CMemoryPool::Free(void* ptr) {
    SHINE_GUARD("CMallocWindows::Free") {
        POOL_CHECK(initialized, "MemInit", 251);
        --currentAllocs;
        POOL_CHECK(ptr, "Ptr", 254);
        PoolInfo* pool = &indirect[(unsigned)ptr >> 24][((unsigned)ptr >> 16) & 255];
        POOL_CHECK(pool->bytes != 0, "Pool->Bytes!=0", 258);
        if (pool->table != &large) {
            if (!pool->first) {
                pool->Unlink();
                pool->Link(pool->table->available);
            }
            FreeBlock* block = (FreeBlock*)ptr;
            block->blocks = 1;
            block->next = pool->first;
            pool->first = block;
            usedBytes -= pool->table->blockSize;
            POOL_CHECK(pool->taken >= 1, "Pool->Taken>=1", 280);
            if (!--pool->taken) {
                pool->Unlink();
                POOL_CHECK(VirtualFree(pool->memory, 0, MEM_RELEASE) != 0,
                           "VirtualFree( Pool->Mem, 0, MEM_RELEASE )!=0", 285);
                osBytes -= pool->committed;
            }
        } else {
            POOL_CHECK(!((unsigned)ptr & 65535), "!((INT)Ptr&65535)", 292);
            usedBytes -= pool->bytes;
            osBytes -= pool->committed;
            POOL_CHECK(VirtualFree(ptr, 0, MEM_RELEASE) != 0,
                       "VirtualFree( Ptr, 0, MEM_RELEASE )!=0", 295);
        }
    } SHINE_UNGUARD
}

void CMemoryPool::DumpStatus() {
    SHINE_GUARD("CMallocWindows::DumpAllocs") {
        CMemoryPool::VerifyFreeList();
        g_pEngineHost->PrintFormatted(4, "Memory Allocation Status\n");
        g_pEngineHost->PrintFormatted(4, "Curr Memory % 5.3fM / % 5.3fM\n", usedBytes / 1048576.0, osBytes / 1048576.0);
        g_pEngineHost->PrintFormatted(4, "Peak Memory % 5.3fM / % 5.3fM\n", peakUsedBytes / 1048576.0, peakOsBytes / 1048576.0);
        g_pEngineHost->PrintFormatted(4, "Allocs      % 6i Current / % 6i Total\n", currentAllocs, totalAllocs);
        g_pEngineHost->PrintFormatted(4, "Block Size Num Pools Cur Allocs Total Allocs Mem Used Mem Waste Efficiency\n");
        g_pEngineHost->PrintFormatted(4, "---------- --------- ---------- ------------ -------- --------- ----------\n");
        int allPools = 0, allTaken = 0, allBytes = 0, allWaste = 0;
        for (int i = 0; i < 49; ++i) {
            PoolTable* table = &tables[i];
            int pools = 0, taken = 0, bytes = 0;
            for (int j = 0; j < 2; ++j) {
                for (PoolInfo* pool = j ? table->available : table->exhausted; pool; pool = pool->next) {
                    ++pools;
                    taken += pool->taken;
                    bytes += pool->bytes;
                    int freeCount = 0;
                    for (FreeBlock* block = pool->first; block; block = block->next)
                        freeCount += block->blocks;
                }
            }
            int waste = bytes - table->blockSize * taken;
            g_pEngineHost->PrintFormatted(4, "% 10i % 9i % 10i % 11iK % 7iK % 8iK % 9.2f%%\n",
                table->blockSize, pools, taken, 0, bytes / 1024, waste / 1024,
                bytes ? 100.0 * bytes / (bytes + waste) : 100.0);
            allPools += pools;
            allTaken += taken;
            allBytes += bytes;
            allWaste += waste;
        }
        g_pEngineHost->PrintFormatted(4, "BlkOverall % 9i % 10i % 11iK % 7iK % 8iK % 9.2f%%\n",
            allPools, allTaken, 0, allBytes / 1024, allWaste / 1024,
            allBytes ? 100.0 * allBytes / (allBytes + allWaste) : 100.0);
    } SHINE_UNGUARD
}

void CMemoryPool::VerifyFreeList() {
    SHINE_GUARD("CMallocWindows::HeapCheck") {
        for (int i = 0; i < 49; ++i) {
            PoolTable* table = &tables[i];
            for (PoolInfo** link = &table->available; *link; link = &(*link)->next) {
                PoolInfo* pool = *link;
                POOL_CHECK(pool->prevLink == link, "Pool->PrevLink==PoolPtr", 402);
                POOL_CHECK(pool->first, "Pool->FirstMem", 403);
                for (FreeBlock* block = pool->first; block; block = block->next) {
                    POOL_CHECK(block->blocks > 0, "Free->Blocks>0", 405);
                }
            }
            for (link = &table->exhausted; *link; link = &(*link)->next) {
                PoolInfo* pool = *link;
                POOL_CHECK(pool->prevLink == link, "Pool->PrevLink==PoolPtr", 410);
                POOL_CHECK(!pool->first, "!Pool->FirstMem", 411);
            }
        }
    } SHINE_UNGUARD
}

unsigned CMemoryPool::GetAllocationSize(unsigned address) {
    if (!address)
        return 0;
    PoolInfo* pool = &indirect[address >> 24][(address >> 16) & 255];
    return pool->table != &large ? pool->table->blockSize : pool->bytes;
}

void CMemoryPool::Initialize() {
    SHINE_GUARD("CMallocWindows::Init") {
        POOL_CHECK(!initialized, "!MemInit", 430);
        initialized = 1;
        SystemInfo info;
        GetSystemInfo(&info);
        pageSize = info.pageSize;
        POOL_CHECK(!(pageSize & (pageSize - 1)), "!(mPageSize&(mPageSize-1))", 437);
        large.available = 0;
        large.exhausted = 0;
        large.blockSize = 0;
        for (unsigned i = 0; i < 49; ++i) {
            tables[i].available = 0;
            tables[i].exhausted = 0;
            tables[i].blockSize = (4 + (i & 3)) << (1 + (i >> 2));
        }
        for (i = 0; i < 32769; ++i) {
            unsigned index = 0;
            while (tables[index].blockSize < i)
                ++index;
            POOL_CHECK(index < 49, "Index<POOL_COUNT", 452);
            sizeToTable[i] = &tables[index];
        }
        for (i = 0; i < 256; ++i)
            indirect[i] = 0;
        POOL_CHECK(tables[48].blockSize == 32768, "POOL_MAX-1==PoolTable[POOL_COUNT-1].BlockSize", 459);
    } SHINE_UNGUARD
}

void CMemoryPool::Shutdown() {}
