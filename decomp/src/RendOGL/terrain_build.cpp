#include "ogl_terrain.h"

extern "C" {
void* __cdecl AllocateProcedurePixelsIfNonzero(uint);
void __fastcall BuildTerrainSectorCollisionPlanes(OGLTerrainSector* sector);
double __cdecl sqrt(double);
#pragma intrinsic(sqrt)
}

struct OGLSectorLink {
    void* next;
    void* prev;
    OGLSectorLink();
};

struct OGLTerrainSectorInit {
    OGLTerrain* terrain;                         // +0x00
    OGLTerrainCollisionMesh* collision;          // +0x04
    float bounds_min[3];                         // +0x08
    float bounds_max[3];                         // +0x14
    float center[3];                             // +0x20
    OGLSectorLink link;                          // +0x2c
    OGLTArray<OGLTerrainSectorSampleAux> samples_aux; // +0x34
    float flBounding_sphere_radius;              // +0x40
    float* heights_33x33;                        // +0x44
    float distance;                              // +0x48
    float lod_error[4];                          // +0x4c
    int texture_tile;                            // +0x5c
    int grid_row;                                // +0x60
    int grid_column;                             // +0x64
    uint display_list[2];                        // +0x68
    uint frame_stamp;                            // +0x70
    uchar visibility_stamp;                      // +0x74
    uchar lod;                                   // +0x75
    uchar previous_lod;                          // +0x76
    uchar pad_77;                                // +0x77

    OGLTerrainSectorInit() {
        heights_33x33 = 0;
        display_list[0] = 0;
        display_list[1] = 0;
        texture_tile = 0;
        distance = 50.0f;
        visibility_stamp = 0;
        frame_stamp = 0;
        lod = 100;
        previous_lod = 100;
        samples_aux.Free();
        terrain = 0;
    }
};
typedef char CheckTerrainSectorInitSize[sizeof(OGLTerrainSectorInit) == 120 ? 1 : -1];

// 0x200256d0: BuildTerrainSectors
int OGLTerrain::BuildTerrainSectors() {
    try {
        aBounds_min[2] = 99999.0f;
        aBounds_min[1] = 99999.0f;
        aBounds_min[0] = 99999.0f;
        aBounds_max[2] = -99999.0f;
        aBounds_max[1] = -99999.0f;
        aBounds_max[0] = -99999.0f;
        for (int x = 0; x < nWidth; x += 32) {
            for (int y = 0; y < nHeight; y += 32) {
                OGLTerrainSector* sector = (OGLTerrainSector*)new OGLTerrainSectorInit();
                sector->InitializeTerrainSectorFromHeightMap(x, y, this);
                BuildTerrainSectorCollisionPlanes(sector);
                sectors.Append(sector);
            }
            if (x == 0)
                nSector_columns = sectors.count;
        }
        sectors.Shrink();
        ((OGLClientEffect*)this)->CompileDisplayList();
        return 1;
    } OGL_CATCH("CRETerrain::mfBuildSectors")
}

// 0x20025dc0: LoadAndBuildTerrain
int OGLTerrain::LoadAndBuildTerrain() {
    try {
        pSmoothed_heightmap = (float*)AllocateProcedurePixelsIfNonzero(nHeight * nWidth * 4);
        for (int y = 0; y < nHeight; ++y) {
            for (int x = 0; x < nWidth; ++x) {
                int dx = x - nCenter_x;
                int dy = y - nCenter_y;
                pSmoothed_heightmap[nWidth * y + x] = (float)sqrt((float)(dy * dy + dx * dx));
            }
        }
        if (!LoadAndSmoothTerrainMaps())
            return 0;
        LoadTerrainAuxiliaryTextures();
        BuildTerrainSectors();
        BuildTerrainSpatialTree();
        return 1;
    } OGL_CATCH("CRETerrain::mfBuild")
}
