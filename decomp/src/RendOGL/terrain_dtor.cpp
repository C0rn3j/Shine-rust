#include "ogl_terrain.h"

extern "C" void __cdecl FreeProcedurePixelsIfNonNull(void*);

// 0x20023ae0
OGLTerrain::~OGLTerrain() {
    if (pHeight_map) {
        FreeProcedurePixelsIfNonNull(pHeight_map);
        pHeight_map = 0;
    }
    if (pSector_mask) {
        FreeProcedurePixelsIfNonNull(pSector_mask);
        pSector_mask = 0;
    }
    if (pSmoothed_heightmap) {
        FreeProcedurePixelsIfNonNull(pSmoothed_heightmap);
        pSmoothed_heightmap = 0;
    }
    visible_sectors.Free();
    for (int i = 0; i < sectors.Count(); ++i) {
        delete sectors[i];
    }
    sectors.Free();
    spatial_nodes.Free();
}
