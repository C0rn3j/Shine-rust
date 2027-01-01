#include "ogl_terrain.h"
#include "ogl_trace.h"

// 0x20027920: OGLTerrainSector::TraceTerrainSectorPlanesCached
int OGLTerrainSector::TraceTerrainSectorPlanesCached(
    OGLTerrainTraceWork* tw, float* start, float* end, OGLTraceResult* trace)
{
    float fracs[2048];
    int sides[2048];
    int hit = 0;
    OGLTerrainCollisionMesh* mesh = collision;
    OGLTerrainCollisionPlane* p = mesh->planes.data;
    int pcount = mesh->planes.count;

    for (int i = 0; i < pcount; ++i, ++p) {
        float offset = p->normal[2] * tw->offsets[p->sign_mask][2]
                     + (p->normal[0] * tw->offsets[p->sign_mask][0]
                      + p->normal[1] * tw->offsets[p->sign_mask][1]);
        float d1 = start[0] * p->normal[0] + start[1] * p->normal[1] + start[2] * p->normal[2] - p->distance + offset;
        float d2 = end[0] * p->normal[0] + end[1] * p->normal[1] + end[2] * p->normal[2] - p->distance + offset;
        if (d1 <= 0.0f) {
            sides[i] = 0;
        } else {
            sides[i] = 1;
        }
        if (d1 == d2) {
            fracs[i] = 99999.0f;
        } else {
            fracs[i] = d1 / (d1 - d2);
            if (fracs[i] <= 0.0f) {
                fracs[i] = 99999.0f;
            }
        }
    }

    OGLTerrainCollisionFace* face = mesh->faces.data;
    for (int i2 = 0; i2 < mesh->faces.count; ++i2, ++face) {
        int pi = face->plane_index;
        if (!sides[pi]) continue;
        float f = fracs[pi];
        if (f < 0.0f || f > trace->fraction) continue;
        int j;
        for (j = 0; j < face->edge_count; ++j) {
            int ei = face->edge_plane_indices[j];
            if (sides[ei]) {
                if (fracs[ei] > f) break;
            } else {
                if (fracs[ei] < f) break;
            }
        }
        if (j == face->edge_count) {
            p = &mesh->planes[pi];
            float offset = p->normal[1] * tw->offsets[p->sign_mask][1]
                         + p->normal[2] * tw->offsets[p->sign_mask][2]
                         + p->normal[0] * tw->offsets[p->sign_mask][0];
            float d1 = start[0] * p->normal[0] + start[1] * p->normal[1] + start[2] * p->normal[2] - p->distance + offset;
            float d2 = end[0] * p->normal[0] + end[1] * p->normal[1] + end[2] * p->normal[2] - p->distance + offset;
            float frac = (float)((d1 - 0.125) / (d1 - d2));
            trace->fraction = frac;
            if (frac < 0.0f) {
                trace->fraction = 0.0f;
            }
            trace->plane.normal[0] = p->normal[0];
            trace->plane.normal[1] = p->normal[1];
            trace->plane.normal[2] = p->normal[2];
            trace->plane.distance = p->distance;
            trace->plane.normal_table_index = (uchar)p->normal_table_index;
            hit = 1;
        }
    }
    return hit;
}
