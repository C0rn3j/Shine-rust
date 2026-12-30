#include "ogl_terrain.h"
#include "ogl_calls.h"

extern "C" {
extern OGLTArray<void*> g_terrainTiles;
extern OGLTextureInfo* DAT_20214664;
void __cdecl FreeProcedurePixelsIfNonNull(void*);
void __cdecl RendererFreeIfNonNull(void*);
}

OGLTerrainSector::~OGLTerrainSector() {
    lod = 100;
    samples_aux.Free();
    if (heights_33x33) { FreeProcedurePixelsIfNonNull(heights_33x33); heights_33x33 = 0; }
    DeleteTerrainSectorDisplayLists();
    if (collision) {
        delete collision;
        collision = 0;
    }
}

void OGLTerrain::RebuildAllTerrainSectorTextures() {
    int idx = 0;
    DAT_20214664 = 0;
    g_terrainTiles.Free();
    for (int y = 0; y < nWidth; y += 32) {
        for (int x = 0; x < nHeight; x += 32) {
            sectors[idx]->BuildTerrainSectorTextureTile();
            ++idx;
        }
    }
    g_terrainTiles.Free();
    if (DAT_20214664) {
        if (DAT_20214664->indexed_pixels) {
            FreeProcedurePixelsIfNonNull(DAT_20214664->indexed_pixels);
            DAT_20214664->indexed_pixels = 0;
        }
        DAT_20214664->state = 0;
    }
    for (int i = 0; i < sectors.count; ++i) {
        sectors[i]->display_list[0] = 0;
        sectors[i]->display_list[1] = 0;
    }
}
