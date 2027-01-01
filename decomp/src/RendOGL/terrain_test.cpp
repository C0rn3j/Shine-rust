#include "ogl_terrain.h"

extern "C" {
extern int g_bTerrain_clip_valid;
OGLPlane g_terrain_contact_plane;
void __cdecl ClipLineAgainstSixTerrainPlanes(float *, float *, int);
double __cdecl fabs(double);
#pragma intrinsic(fabs)
}

// 0x20028680
int OGLTerrain::TestAgainstTerrainSectors(void *box, float *point, void **out_plane, float *out_dist) {
    OGLTerrainTraceWork *tw = (OGLTerrainTraceWork *)box;
    g_bTerrain_clip_valid = 0;
    ClipLineAgainstSixTerrainPlanes(point, point, 0);
    if (!g_bTerrain_clip_valid) return 0;
    int row = (int)((point[0] - aBounds_min[0]) / flScale_x * (1.0f / 32));
    int col = (int)((point[1] - aBounds_min[1]) / flScale_y * (1.0f / 32));
    for (int x = -1; x < 2; ++x) {
        int r = row + x;
        if (r < 0 || r >= nSector_columns) continue;
        for (int y = -1; y < 2; ++y) {
            int c = col + y;
            if (c < 0) continue;
            int index = r * nSector_columns + c;
            if (index < 0 || index >= sectors.count) continue;
            OGLTerrainCollisionMesh *mesh = sectors[index]->collision;
            if (!mesh) goto next_sector;
            int i;
            for (i = 0; i < 3; ++i)
                if (tw->mins[i] > mesh->bounds_max[i] || tw->maxs[i] < mesh->bounds_min[i]) goto next_sector;

            {
                uchar sides[2048];
                OGLTerrainCollisionPlane *planes = mesh->planes.data;
                int count = mesh->planes.count;
                for (i = 0; i < count; ++i) {
                    OGLTerrainCollisionPlane *p = &mesh->planes[i];
                    float point_z = point[2];
                    const float &d = point[0] * p->normal[0] +
                                     (point[1] * p->normal[1] + point_z * p->normal[2]) - p->distance;
                    int mask = p->sign_mask;
                    const float &radius = (float)fabs(
                        tw->offsets[mask][0] * p->normal[0] +
                        (tw->offsets[mask][1] * p->normal[1] + tw->offsets[mask][2] * p->normal[2]));
                    if (d < -radius)
                        sides[i] = 0;
                    else if (d > radius)
                        sides[i] = 1;
                    else
                        sides[i] = 2;
                }
                int nfaces = mesh->faces.count;
                OGLTerrainCollisionFace *face = mesh->faces.data;
                for (i = 0; i < nfaces; ++i, ++face) {
                    if (sides[face->plane_index] != 2) continue;
                    int j;
                    for (j = 0; j < face->edge_count; ++j)
                        if (sides[face->edge_plane_indices[j]] == 1) break;
                    if (j != face->edge_count) continue;
                    // With both outputs the caller wants the shallowest contact, not a solid flag.
                    if (!out_plane || !out_dist) return 1;
                    int best = 0;
                    float distance = -1000000.0f;
                    face = &mesh->faces[i];
                    for (; i < nfaces; ++i, ++face) {
                        int pi = face->plane_index;
                        if (sides[pi] != 2) continue;
                        int j;
                        for (j = 0; j < face->edge_count; ++j)
                            if (sides[face->edge_plane_indices[j]] == 1) break;
                        if (j != face->edge_count) continue;
                        OGLTerrainCollisionPlane *p = &planes[pi];
                        const float &dist = point[0] * p->normal[0] + point[1] * p->normal[1] +
                                            point[2] * p->normal[2] - p->distance;
                        const float &radius = (float)fabs(tw->offsets[p->sign_mask][0] * p->normal[0] +
                                                          tw->offsets[p->sign_mask][1] * p->normal[1] +
                                                          tw->offsets[p->sign_mask][2] * p->normal[2]);
                        float d = dist - radius;
                        if (d <= 0 && d > distance) {
                            best = pi;
                            distance = d;
                        }
                    }
                    if (distance > -32 && (!*out_plane || distance > *out_dist)) {
                        g_terrain_contact_plane.normal_table_index = (uchar)planes[best].normal_table_index;
                        g_terrain_contact_plane.distance = mesh->planes[best].distance;
                        g_terrain_contact_plane.sign_bits = (uchar)mesh->planes[best].sign_mask;
                        g_terrain_contact_plane.normal[0] = mesh->planes[best].normal[0];
                        g_terrain_contact_plane.normal[1] = mesh->planes[best].normal[1];
                        g_terrain_contact_plane.normal[2] = mesh->planes[best].normal[2];
                        *out_plane = &g_terrain_contact_plane;
                        *out_dist = distance;
                    }
                    break;
                }
            }
        next_sector:;
        }
    }
    return 0;
}
