#include "ogl_terrain.h"

struct OGLIntrusiveLink {
    OGLIntrusiveLink* next;
    OGLIntrusiveLink* prev;

    void Init() {
        next = prev = this;
    }
};

// 0x20025c10: BuildTerrainSpatialTree
void OGLTerrain::BuildTerrainSpatialTree() {
    try {
        OGLTArray<OGLTerrainSpatialNode>& nodes = *(OGLTArray<OGLTerrainSpatialNode>*)&visible_sectors;
        nodes.Free();
        float mins[3];
        float maxs[3];
        mins[0] = aBounds_min[0] - 1.0f;
        mins[1] = aBounds_min[1] - 1.0f;
        mins[2] = aBounds_min[2] - 1.0f;
        maxs[0] = aBounds_max[0] + 1.0f;
        maxs[1] = aBounds_max[1] + 1.0f;
        maxs[2] = aBounds_max[2] + 1.0f;
        BuildTerrainSpatialNodesRecursive(0, mins, maxs);
        nodes.Shrink();
        for (int i = 0; i < nodes.count; ++i) {
            OGLTerrainSpatialNode* node = &nodes[i];
            ((OGLIntrusiveLink*)&node->sector_list_next)->Init();
            node->child[0] = &nodes[(int)node->child[0]];
            node->child[1] = &nodes[(int)node->child[1]];
        }
        for (int j = 0; j < sectors.count; ++j) {
            sectors[j]->LinkTerrainSectorToSpatialNode();
        }
    } OGL_CATCH("CRETerrain::mfCreateTree")
}
