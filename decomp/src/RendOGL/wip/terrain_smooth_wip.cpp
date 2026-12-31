#include "ogl_terrain.h"

struct OGLTerrainSmooth : OGLTerrain {
    int LoadTerrainHeightField();
    int LoadTerrainMaterialIndexMap();
    void LoadAndSmoothTerrainMaps();
};

// 0x200244f0: LoadAndSmoothTerrainMaps
void OGLTerrainSmooth::LoadAndSmoothTerrainMaps() {
    try {
        if (!LoadTerrainHeightField()) return;
        if (!LoadTerrainMaterialIndexMap()) return;
        int stride = nHeightmap_stride;
        for (int y = 0; y <= nHeight; ++y) {
            pHeight_map[y * stride] = 0.0f;
            pHeight_map[y * stride + nWidth] = 0.0f;
        }
        for (int x = 0; x <= nWidth; ++x) {
            pHeight_map[x] = 0.0f;
            pHeight_map[nHeight * stride + x] = 0.0f;
        }
        for (y = 0; y < nHeight - 1; ++y) {
            for (int x = 0; x < nWidth - 1; ++x) {
                int r0 = y * stride + x;
                int r1 = (y + 1) * stride + x;
                int r2 = (y + 2) * stride + x;
                float* hm = pHeight_map;
                hm[r1 + 1] = (float)((hm[r0 + 2] + hm[r0 + 1] + hm[r1 + 2]
                                    + hm[r2 + 2] + hm[r2 + 1] + hm[r0]
                                    + hm[r1] + hm[r2] + hm[r1 + 1]) * (1.0 / 9.0));
            }
        }
        for (y = nHeight - 2; y >= 0; --y) {
            for (int x = nWidth - 2; x >= 0; --x) {
                int r0 = y * stride + x;
                int r1 = (y + 1) * stride + x;
                int r2 = (y + 2) * stride + x;
                float* hm = pHeight_map;
                hm[r1 + 1] = (float)((hm[r0 + 2] + hm[r0 + 1] + hm[r1 + 2]
                                    + hm[r2 + 2] + hm[r2 + 1] + hm[r0]
                                    + hm[r1] + hm[r2] + hm[r1 + 1]) * (1.0 / 9.0));
            }
        }
    } OGL_CATCH("CRETerrain::mfLoadMaps")
}
