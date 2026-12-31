#include "ogl_terrain.h"

struct OGLIntrusiveLink {
    OGLIntrusiveLink* next;
    OGLIntrusiveLink* prev;

    void InsertAfter(OGLIntrusiveLink* head) {
        prev = head;
        next = head->next;
        next->prev = this;
        prev->next = this;
    }
};

// 0x20025100: OGLTerrainSector::LinkTerrainSectorToSpatialNode
void OGLTerrainSector::LinkTerrainSectorToSpatialNode() {
    float mins[3], maxs[3];
    maxs[0] = bounds_max[0] - 1.0f;
    maxs[1] = bounds_max[1] - 1.0f;
    maxs[2] = bounds_max[2] - 1.0f;
    mins[0] = bounds_min[0] + 1.0f;
    mins[1] = bounds_min[1] + 1.0f;
    mins[2] = bounds_min[2] + 1.0f;
    OGLTerrainSpatialNode* node = (OGLTerrainSpatialNode*)terrain->visible_sectors.data;
    while (1) {
        int axis = node->split_axis;
        if (axis == -1) break;
        if (mins[axis] > node->split_distance) node = node->child[0];
        else if (maxs[axis] < node->split_distance) node = node->child[1];
        else break;
    }
    ((OGLIntrusiveLink*)&spatial_next)->InsertAfter((OGLIntrusiveLink*)&node->sector_list_next);
}
