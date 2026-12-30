#include "ogl_terrain.h"

extern "C" {
extern OGLRenderer* g_pRenderer;
}

// 0x20026c70: RenderVisibleTerrain
void OGLTerrain::Slot04() {
    g_pRenderer->batch_counters.batches++;
    OGLTArray<OGLTerrainSector*>& vis = *(OGLTArray<OGLTerrainSector*>*)&spatial_nodes;
    vis.count = 0;
    nVisibility_empty_flags_10d4 = 0;
    TraverseTerrainSpatialTreeVisible((OGLTerrainSpatialNode*)visible_sectors.data, 15);
    AdjustVisibleTerrainNeighborLods();
    RenderVisibleTerrainChunks();
    nVisibility_empty_flags_10d4 |= (vis.count == 0);
}
