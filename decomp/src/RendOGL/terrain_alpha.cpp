#include "ogl_terrain.h"
#include "ogl_calls.h"

struct OGLTerrainSectorAlpha : OGLTerrainSector {
    void DrawTerrainChunkGridWithHeightAlpha(int step);
};

static __forceinline float TerrainAlpha(OGLTerrain* terrain, int y, int x) {
    float distance;
    if (x >= 0 && x < terrain->nWidth && y >= 0 && y < terrain->nHeight)
        distance = terrain->pSmoothed_heightmap[y * terrain->nWidth + x];
    else
        distance = (float)(terrain->nHeight / 2 + terrain->nWidth / 2);
    return 16.0f - distance * terrain->flHeight_alpha_scale;
}

// 0x20077f10
void OGLTerrainSectorAlpha::DrawTerrainChunkGridWithHeightAlpha(int step) {
    OGLTerrain* terrain = this->terrain;
    float base_x = (float)grid_row;
    float base_y = (float)grid_column;
    float stride = (float)step;
    int delta = step * 33;
    int x = 0;
    int row1 = delta;
    int row0 = 0;
    do {
        float fx = (float)x;
        float fx1 = fx + stride;
        glBegin(5);
        float u0 = fx * (1.0f / 32.0f);
        float wx0 = fx + base_x;
        float u1 = fx1 * (1.0f / 32.0f);
        float wx1 = fx1 + base_x;
        for (int y = 0; y <= 32; y += step) {
            float fy = (float)y;
            float z0 = heights_33x33[row0 + y];
            int iy = (int)(grid_column + y - *(float*)&terrain->unknown_1070[0]);
            int ix = (int)(grid_row + x - *(float*)&terrain->unknown_1070[1]);
            glColor4f(1, 1, 1, TerrainAlpha(terrain, iy, ix));
            float v = fy * (1.0f / 32.0f);
            glMultiTexCoord2fARB(0x84c0, v, u0);
            glMultiTexCoord2fARB(0x84c1, fy * terrain->flDetail_texcoord_scale, fx * terrain->flDetail_texcoord_scale);
            float wy = fy + base_y;
            glVertex3f(wx0 * terrain->flScale_x, wy * terrain->flScale_y, z0);

            float z1 = heights_33x33[row1 + y];
            iy = (int)(grid_column + y - *(float*)&terrain->unknown_1070[0]);
            ix = (int)(grid_row + x - *(float*)&terrain->unknown_1070[1] + step);
            glColor4f(1, 1, 1, TerrainAlpha(terrain, iy, ix));
            glMultiTexCoord2fARB(0x84c0, v, u1);
            glMultiTexCoord2fARB(0x84c1, fy * terrain->flDetail_texcoord_scale, fx1 * terrain->flDetail_texcoord_scale);
            glVertex3f(wx1 * terrain->flScale_x, wy * terrain->flScale_y, z1);
        }
        glEnd();
        row1 += delta;
        row0 += delta;
        x += step;
    } while (x < 32);
}
