#include "../memory_pool.h"
#include "../network_schedule.h"

struct CWorldCollision {
    unsigned char trace[0xb0];
    int headnode;
    unsigned char fieldsb4[0x7ee8 - 0xb4];

    CWorldCollision() : headnode(0) {}
};

CWorldCollision g_worldCollision;

WinsockLanDriver g_lanDriver;
extern "C" int __cdecl WinsockLoadFunctions();
int g_lanSocketActive = WinsockLoadFunctions();

ShineAllocator* g_pMemoryAllocator;

CMemoryPool g_memoryPool;
