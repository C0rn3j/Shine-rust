#include "ogl_terrain.h"

struct OGLIntrusiveLink {
    OGLIntrusiveLink* next;
    OGLIntrusiveLink* prev;

    void Init() {
        next = prev = this;
    }
};

int OGLTerrain::BuildTerrainSpatialNodesRecursive(int depth, float* mins, float* maxs) {
    int index = tree_nodes.count;
    tree_nodes.Grow(1);
    OGLTerrainSpatialNode* node = &tree_nodes[index];
    node->bounds_min[0] = mins[0]; node->bounds_min[1] = mins[1]; node->bounds_min[2] = mins[2];
    node->bounds_max[0] = maxs[0]; node->bounds_max[1] = maxs[1]; node->bounds_max[2] = maxs[2];
    if (depth == 12) {
        node->child[1] = 0;
        node->child[0] = 0;
        node->split_axis = -1;
        return index;
    }

    float low_mins[3];
    low_mins[0] = maxs[0] - mins[0];
    low_mins[1] = maxs[1] - mins[1];
    if (low_mins[0] > low_mins[1]) node->split_axis = 0;
    else node->split_axis = 1;
    node->split_distance = (mins[node->split_axis] + maxs[node->split_axis]) * 0.5;
    float high_mins[3], low_maxs[3], high_maxs[3];
    low_mins[0] = mins[0]; low_mins[1] = mins[1]; low_mins[2] = mins[2];
    high_mins[0] = mins[0]; high_mins[1] = mins[1]; high_mins[2] = mins[2];
    low_maxs[0] = maxs[0]; low_maxs[1] = maxs[1]; low_maxs[2] = maxs[2];
    high_maxs[0] = maxs[0]; high_maxs[1] = maxs[1]; high_maxs[2] = maxs[2];
    high_mins[node->split_axis] = node->split_distance;
    low_maxs[node->split_axis] = high_mins[node->split_axis];

    // Recursion can move the array. BuildTerrainSpatialTree converts the
    // stored indices to pointers after the final Shrink().
    int high = BuildTerrainSpatialNodesRecursive(depth + 1, high_mins, high_maxs);
    int low = BuildTerrainSpatialNodesRecursive(depth + 1, low_mins, low_maxs);
    tree_nodes[index].child[0] = (OGLTerrainSpatialNode*)high;
    tree_nodes[index].child[1] = (OGLTerrainSpatialNode*)low;
    return index;
}

// 0x20025c10: BuildTerrainSpatialTree
void OGLTerrain::BuildTerrainSpatialTree() {
    try {
        OGLTArray<OGLTerrainSpatialNode>& nodes = tree_nodes;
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
