#include "ogl_terrain.h"
#include "ogl_view.h"
#include "ogl_cvars.h"

extern "C" {
extern int g_nRender_frame_counter;
int __cdecl ClassifyBoundsAgainstPlane(float*, float*, OGLPlane*);
}

// 0x200269b0: OGLTerrain::TraverseTerrainSpatialTreeVisible
void OGLTerrain::TraverseTerrainSpatialTreeVisible(OGLTerrainSpatialNode* node, uint mask) {
    if (!g_cvar_r_NoCull.integer_value) {
        if (mask & 1) {
            int r = ClassifyBoundsAgainstPlane(node->bounds_min, node->bounds_max, &g_OGLViewState.frustum_planes[0]);
            if (r == 2) return;
            if (r == 1) mask &= ~1;
        }
        if (mask & 2) {
            int r = ClassifyBoundsAgainstPlane(node->bounds_min, node->bounds_max, &g_OGLViewState.frustum_planes[1]);
            if (r == 2) return;
            if (r == 1) mask &= ~2;
        }
        if (mask & 4) {
            int r = ClassifyBoundsAgainstPlane(node->bounds_min, node->bounds_max, &g_OGLViewState.frustum_planes[2]);
            if (r == 2) return;
            if (r == 1) mask &= ~4;
        }
        if (mask & 8) {
            int r = ClassifyBoundsAgainstPlane(node->bounds_min, node->bounds_max, &g_OGLViewState.frustum_planes[3]);
            if (r == 2) return;
            if (r == 1) mask &= ~8;
        }
    }
    if (node->split_axis != -1) {
        TraverseTerrainSpatialTreeVisible(node->child[0], mask);
        TraverseTerrainSpatialTreeVisible(node->child[1], mask);
    }
    CollectVisibleTerrainNodeSectors(node);
}

// 0x20026a90: OGLTerrainSector::PropagateTerrainNeighborLod
void OGLTerrainSector::PropagateTerrainNeighborLod(uchar neighbor_lod) {
    if (visibility_stamp != (uchar)g_nRender_frame_counter) return;
    if (lod >= 100 || lod <= neighbor_lod + 1) return;
    lod = neighbor_lod + 1;
    int r = grid_row >> 5;
    int c = grid_column >> 5;
    OGLTerrain* t = terrain;
    if (r + 1 < 32) t->sectors[(r + 1) * t->nSector_columns + c]->PropagateTerrainNeighborLod(lod);
    if (c + 1 < 32) t->sectors[r * t->nSector_columns + c + 1]->PropagateTerrainNeighborLod(lod);
    if (r > 0) t->sectors[(r - 1) * t->nSector_columns + c]->PropagateTerrainNeighborLod(lod);
    if (c > 0) t->sectors[r * t->nSector_columns + c - 1]->PropagateTerrainNeighborLod(lod);
}

// 0x20026b90: OGLTerrain::AdjustVisibleTerrainNeighborLods
void OGLTerrain::AdjustVisibleTerrainNeighborLods() {
    for (int i = 0; i < spatial_nodes.count; ++i) {
        OGLTerrainSector* s = ((OGLTerrainSector**)spatial_nodes.data)[i];
        int r = s->grid_row >> 5;
        int c = s->grid_column >> 5;
        if (r + 1 < 32) sectors[(r + 1) * nSector_columns + c]->PropagateTerrainNeighborLod(s->lod);
        if (c + 1 < 32) sectors[r * nSector_columns + c + 1]->PropagateTerrainNeighborLod(s->lod);
        if (r > 0) sectors[(r - 1) * nSector_columns + c]->PropagateTerrainNeighborLod(s->lod);
        if (c > 0) sectors[r * nSector_columns + c - 1]->PropagateTerrainNeighborLod(s->lod);
    }
}
