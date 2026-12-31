#include "ogl_terrain.h"
#include "ogl_calls.h"

struct OGLTerrainSectorDL : OGLTerrainSector {
    void DrawTerrainChunkFullDetailDisplayList();
};

void OGLTerrainSectorDL::DrawTerrainChunkFullDetailDisplayList() {
    OGLTerrain* terrain = this->terrain;
    if (this->display_list[1]) {
        glCallList(this->display_list[1]);
        return;
    }

    float base_x = (float)this->grid_row;
    float base_y = (float)this->grid_column;
    glNewList(this->display_list[1] = glGenLists(1), 0x1300);

    int idx = 0;
    for (int x = 0; x < 32; ++x) {
        float fx = (float)x;
        float fx1 = fx + 1.0f;
        glBegin(5);
        float u0 = fx * (1.0f / 32.0f);
        float wx0 = fx + base_x;
        float u1 = fx1 * (1.0f / 32.0f);
        float wx1 = fx1 + base_x;
        for (int y = 0; y <= 32; ++y) {
            float fy = (float)y;
            float z0 = this->heights_33x33[idx];
            float v = fy * (1.0f / 32.0f);
            glMultiTexCoord2fARB(0x84c0, v, u0);
            glMultiTexCoord2fARB(0x84c1, fy * terrain->flDetail_texcoord_scale, fx * terrain->flDetail_texcoord_scale);
            float wy = fy + base_y;
            glVertex3f(wx0 * terrain->flScale_x, wy * terrain->flScale_y, z0);

            float z1 = this->heights_33x33[idx + 33];
            glMultiTexCoord2fARB(0x84c0, v, u1);
            glMultiTexCoord2fARB(0x84c1, fy * terrain->flDetail_texcoord_scale, fx1 * terrain->flDetail_texcoord_scale);
            glVertex3f(wx1 * terrain->flScale_x, wy * terrain->flScale_y, z1);
            ++idx;
        }
        glEnd();
    }

    glEndList();
    glCallList(this->display_list[1]);
}
