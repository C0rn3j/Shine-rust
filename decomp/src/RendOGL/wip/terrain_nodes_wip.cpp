#include "ogl_terrain.h"

// 0x20025920: OGLTerrain::BuildTerrainSpatialNodesRecursive
int OGLTerrain::BuildTerrainSpatialNodesRecursive(int depth, float* mins, float* maxs) {
    OGLTArray<OGLTerrainSpatialNode>& nodes = *(OGLTArray<OGLTerrainSpatialNode>*)&visible_sectors;
    int index = nodes.count;
    int cap = nodes.capacity;
    int& n = nodes.count;
    n += 1;
    if (n > cap) {
        nodes.capacity = n + (n >> 2) + 0x20;
        nodes.data = (OGLTerrainSpatialNode*)ReallocateMemory(nodes.data, nodes.capacity * sizeof(OGLTerrainSpatialNode), "TArray");
    }
    OGLTerrainSpatialNode* node = &nodes[index];
    node->bounds_min[0] = mins[0]; node->bounds_min[1] = mins[1]; node->bounds_min[2] = mins[2];
    node->bounds_max[0] = maxs[0]; node->bounds_max[1] = maxs[1]; node->bounds_max[2] = maxs[2];
    if (depth == 12) {
        node->child[1] = 0; node->child[0] = 0; node->split_axis = -1;
        return index;
    }
    float size[3];
    size[0] = maxs[0] - mins[0];
    size[1] = maxs[1] - mins[1];
    if (size[0] > size[1]) node->split_axis = 0;
    else node->split_axis = 1;
    node->split_distance = (mins[node->split_axis] + maxs[node->split_axis]) * 0.5;
    float b[3], c[3], d[3];
    size[0] = mins[0]; size[1] = mins[1]; size[2] = mins[2];
    b[0] = mins[0]; b[1] = mins[1]; b[2] = mins[2];
    c[0] = maxs[0]; c[1] = maxs[1]; c[2] = maxs[2];
    d[0] = maxs[0]; d[1] = maxs[1]; d[2] = maxs[2];
    b[node->split_axis] = node->split_distance;
    c[node->split_axis] = b[node->split_axis];
    int c0 = BuildTerrainSpatialNodesRecursive(depth + 1, b, d);
    int c1 = BuildTerrainSpatialNodesRecursive(depth + 1, size, c);
    nodes[index].child[0] = (OGLTerrainSpatialNode*)c0;
    nodes[index].child[1] = (OGLTerrainSpatialNode*)c1;
    return index;
}
