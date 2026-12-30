#include "../memory_pool.h"
#include "../network_schedule.h"
#include "../world_collision.h"

CWorldCollision g_worldCollision;

WinsockLanDriver g_lanDriver;
extern "C" int __cdecl WinsockLoadFunctions();
int g_lanSocketActive = WinsockLoadFunctions();

ShineAllocator* g_pMemoryAllocator;

CMemoryPool g_memoryPool;
