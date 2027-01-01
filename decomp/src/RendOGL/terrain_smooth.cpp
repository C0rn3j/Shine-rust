#include "ogl_terrain.h"

// 0x200244f0: LoadAndSmoothTerrainMaps
int OGLTerrain::LoadAndSmoothTerrainMaps() {
    try {
        if (!LoadTerrainHeightField()) return 0;
        if (!LoadTerrainMaterialIndexMap()) return 0;
        int stride = nHeightmap_stride;
        int r0, r1, r2;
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
                r0 = y * stride;
                r1 = (y + 1) * stride;
                r2 = (y + 2) * stride;
                pHeight_map[r1 + x + 1] = (float)(
                    (pHeight_map[r0 + x + 2] + pHeight_map[r0 + x + 1] + pHeight_map[r1 + x + 2]
                   + pHeight_map[r2 + x + 2] + pHeight_map[r2 + x + 1] + pHeight_map[r0 + x]
                   + pHeight_map[r1 + x] + pHeight_map[r2 + x] + pHeight_map[r1 + x + 1]) * (1.0 / 9.0));
            }
        }
        for (y = nHeight - 2; y >= 0; --y) {
            for (int x = nWidth - 2; x >= 0; --x) {
                r0 = y * stride;
                r1 = (y + 1) * stride;
                r2 = (y + 2) * stride;
                pHeight_map[r1 + x + 1] = (float)(
                    (pHeight_map[r0 + x + 2] + pHeight_map[r0 + x + 1] + pHeight_map[r1 + x + 2]
                   + pHeight_map[r2 + x + 2] + pHeight_map[r2 + x + 1] + pHeight_map[r0 + x]
                   + pHeight_map[r1 + x] + pHeight_map[r2 + x] + pHeight_map[r1 + x + 1]) * (1.0 / 9.0));
            }
        }
        // The success path falls through with the final negative y in EAX.
    } OGL_CATCH("CRETerrain::mfLoadMaps")
}
