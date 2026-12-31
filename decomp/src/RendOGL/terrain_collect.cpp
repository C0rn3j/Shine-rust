#include "ogl_terrain.h"
#include "ogl_view.h"

extern "C" {
extern int g_nRender_frame_counter;
int __cdecl IsBoundsOutsideViewFrustum(float*, float*);
double __cdecl sqrt(double);
#pragma intrinsic(sqrt)
}

struct OGLIntrusiveLink {
    OGLIntrusiveLink* next;
    OGLIntrusiveLink* prev;
};

// 0x200267f0: OGLTerrain::CollectVisibleTerrainNodeSectors
void OGLTerrain::CollectVisibleTerrainNodeSectors(OGLTerrainSpatialNode* node) {
    OGLIntrusiveLink* head = (OGLIntrusiveLink*)&node->sector_list_next;
    for (OGLIntrusiveLink* link = head->prev; link != head; ) {
        OGLTerrainSector* sector = (OGLTerrainSector*)((uchar*)link - 0x2c);
        link = link->prev;
        if (IsBoundsOutsideViewFrustum(sector->bounds_min, sector->bounds_max)) continue;
        float dx = sector->center[0] - g_OGLViewState.aOrigin[0];
        float dy = sector->center[1] - g_OGLViewState.aOrigin[1];
        float dz = sector->center[2] - g_OGLViewState.aOrigin[2];
        float dist = (float)sqrt(dz * dz + dy * dy + dx * dx);
        sector->distance = dist;
        if (dist > flView_distance) continue;
        sector->visibility_stamp = (uchar)g_nRender_frame_counter;
        if (dist < 48.0f) {
            sector->lod = 0;
        } else {
            float scaled = dist * sector->terrain->flLod_bias;
            int lod = 3;
            while (lod > 0 && sector->lod_error[lod] >= scaled) {
                --lod;
            }
            sector->lod = (uchar)lod;
        }
        if (!sector->texture_tile) {
            sector->BuildTerrainSectorTextureTile();
        }
        if (sector->distance > flView_distance_minus_64) {
            sector->lod = 3;
        }
        if (sector->bounds_min[2] < flDetail_scale) {
            sector->lod = 3;
        }
        uint need = (sector->bounds_max[2] < flDetail_scale || sector->distance < flFog_distance) ? 1 : 0;
        nVisibility_empty_flags_10d4 |= need;
        int idx = spatial_nodes.AddOne();
        spatial_nodes[idx] = (OGLTerrainSpatialNode*)sector;
    }
}
