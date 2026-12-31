#include "ogl_terrain.h"
#include "ogl_trace.h"

extern "C" {
extern OGLPlane g_aTerrain_clip_planes[6];
extern float g_aTerrain_clipped_end[3];
extern float g_aTerrain_clipped_start[3];
extern int g_bTerrain_clip_valid;
int __cdecl FindBestNormalTableIndex(float*);
double __cdecl sqrt(double);
double __cdecl fabs(double);
#pragma intrinsic(sqrt, fabs)
}

// 0x20026e10: ClipLineAgainstSixTerrainPlanes
extern "C" void __cdecl ClipLineAgainstSixTerrainPlanes(float* start, float* end, int plane_index) {
    if (plane_index == 6) {
        g_aTerrain_clipped_start[0] = start[0];
        g_aTerrain_clipped_start[1] = start[1];
        g_aTerrain_clipped_start[2] = start[2];
        g_aTerrain_clipped_end[0] = end[0];
        g_aTerrain_clipped_end[1] = end[1];
        g_aTerrain_clipped_end[2] = end[2];
        g_bTerrain_clip_valid = 1;
        return;
    }
    OGLPlane* p = &g_aTerrain_clip_planes[plane_index];
    float d0 = p->normal[0] * start[0] + p->normal[1] * start[1] + p->normal[2] * start[2] - p->distance;
    float d1 = p->normal[0] * end[0] + p->normal[1] * end[1] + p->normal[2] * end[2] - p->distance;
    if (d0 <= 0.1 && d1 <= 0.1)
        return;
    if (d0 >= 0.0f && d1 >= 0.0f) {
        ClipLineAgainstSixTerrainPlanes(start, end, plane_index + 1);
        return;
    }
    float t = d0 / (d0 - d1);
    float mid[3];
    mid[0] = (end[0] - start[0]) * t + start[0];
    mid[1] = (end[1] - start[1]) * t + start[1];
    mid[2] = (end[2] - start[2]) * t + start[2];
    if (d0 > 0.0f) {
        ClipLineAgainstSixTerrainPlanes(start, mid, plane_index + 1);
        return;
    }
    ClipLineAgainstSixTerrainPlanes(mid, end, plane_index + 1);
}

// 0x20027630: FindOrAddTerrainCollisionPlane
extern "C" int __cdecl FindOrAddTerrainCollisionPlane(
    OGLTerrainCollisionMesh* collision_mesh,
    float* normal,
    float distance,
    float* edge0,
    float* edge1,
    float* edge2)
{
    for (int i = 0; i < collision_mesh->planes.count; ++i) {
        OGLTerrainCollisionPlane* p = &collision_mesh->planes[i];
        if (p->normal[0] * normal[0] + p->normal[1] * normal[1] + p->normal[2] * normal[2] < 0.0f)
            continue;
        float d = edge0[0] * p->normal[0] + edge0[1] * p->normal[1] + edge0[2] * p->normal[2] - p->distance;
        if (d < -0.1 || d > 0.1)
            continue;
        d = edge1[0] * p->normal[0] + edge1[1] * p->normal[1] + edge1[2] * p->normal[2] - p->distance;
        if (d < -0.1 || d > 0.1)
            continue;
        d = edge2[0] * p->normal[0] + edge2[1] * p->normal[1] + edge2[2] * p->normal[2] - p->distance;
        if (d < -0.1 || d > 0.1)
            continue;
        return i;
    }
    OGLTerrainCollisionPlane plane;
    plane.normal[0] = normal[0];
    plane.normal[1] = normal[1];
    plane.normal[2] = normal[2];
    plane.distance = distance;
    uint mask = 0;
    for (int j = 0; j < 3; ++j) {
        if (plane.normal[j] < 0.0f)
            mask |= 1 << j;
    }
    plane.sign_mask = mask;
    plane.normal_table_index = FindBestNormalTableIndex(plane.normal);
    collision_mesh->planes.Append(plane);
    return collision_mesh->planes.count - 1;
}

// 0x20027530: FindOrAddTerrainPlaneFromTriangle
extern "C" int __cdecl FindOrAddTerrainPlaneFromTriangle(
    OGLTerrainCollisionMesh* collision_mesh,
    float* vertex0,
    float* vertex1,
    float* vertex2)
{
    float d1[3], d2[3], normal[3];
    d1[0] = vertex1[0] - vertex0[0];
    d1[1] = vertex1[1] - vertex0[1];
    d1[2] = vertex1[2] - vertex0[2];
    d2[0] = vertex2[0] - vertex0[0];
    d2[1] = vertex2[1] - vertex0[1];
    d2[2] = vertex2[2] - vertex0[2];
    normal[0] = d2[1] * d1[2] - d2[2] * d1[1];
    normal[1] = d2[2] * d1[0] - d2[0] * d1[2];
    normal[2] = d2[0] * d1[1] - d2[1] * d1[0];
    float len = (float)sqrt(normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]);
    if (len != 0.0f) {
        len = 1.0f / len;
        normal[0] = len * normal[0];
        normal[1] = len * normal[1];
        normal[2] = len * normal[2];
        float dist = normal[0] * vertex0[0] + normal[1] * vertex0[1] + normal[2] * vertex0[2];
        return FindOrAddTerrainCollisionPlane(collision_mesh, normal, dist, vertex0, vertex1, vertex2);
    }
    return -1;
}

// 0x20027800: BuildTerrainCollisionEdgePlane
extern "C" void __cdecl BuildTerrainCollisionEdgePlane(
    int* plane_index_out,
    OGLTerrainCollisionMesh* collision_mesh,
    OGLTerrainCollisionFace* face,
    float* edge_start,
    float* edge_end)
{
    float ex = edge_end[0] - edge_start[0];
    float ey = edge_end[1] - edge_start[1];
    float ez = edge_end[2] - edge_start[2];
    OGLTerrainCollisionPlane* p = &collision_mesh->planes[face->plane_index];
    float n[3], third[3];
    n[0] = ez * p->normal[1] - ey * p->normal[2];
    n[1] = ex * p->normal[2] - ez * p->normal[0];
    n[2] = ey * p->normal[0] - ex * p->normal[1];
    float len = (float)sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]);
    if (len != 0.0f) {
        len = 1.0f / len;
        n[0] = len * n[0];
        n[1] = len * n[1];
        n[2] = len * n[2];
    }
    float d = n[0] * edge_start[0] + n[1] * edge_start[1] + n[2] * edge_start[2];
    third[0] = p->normal[0] * 4.0f + edge_start[0];
    third[1] = p->normal[1] * 4.0f + edge_start[1];
    third[2] = p->normal[2] * 4.0f + edge_start[2];
    *plane_index_out = FindOrAddTerrainCollisionPlane(collision_mesh, n, d, edge_start, edge_end, third);
}

// 0x20027be0: OGLTerrainSector::ClipTraceIntervalAgainstPlane
int OGLTerrainSector::ClipTraceIntervalAgainstPlane(
    float* plane,
    float* start,
    float* end,
    float* enter_fraction,
    float* exit_fraction,
    int* enter_updated)
{
    *enter_updated = 0;
    float d1 = plane[2] * start[2] + plane[1] * start[1] + plane[0] * start[0] - plane[3];
    float d2 = plane[2] * end[2] + plane[1] * end[1] + plane[0] * end[0] - plane[3];
    if (d1 > 0.0f) {
        if (d2 >= 0.125 || d2 >= d1) return 0;
        goto enter;
    }
    if (d2 <= 0.0f) return 1;
    if (d1 > d2) {
    enter:
        float f = (d1 - 0.125) / (d1 - d2);
        if (f < 0.0f) f = 0.0f;
        if (f <= *enter_fraction) return 1;
        *enter_fraction = f;
        *enter_updated = 1;
        return 1;
    }
    float f = (d1 + 0.125) / (d1 - d2);
    if (f > 1.0f) f = 1.0f;
    if (f >= *exit_fraction) return 1;
    *exit_fraction = f;
    return 1;
}

// 0x20027d30: OGLTerrainSector::TraceTerrainSectorCollision
int OGLTerrainSector::TraceTerrainSectorCollision(
    OGLTerrainTraceWork* tw,
    float* start,
    float* end,
    OGLTraceResult* trace,
    int use_cache)
{
    OGLTerrainCollisionMesh* mesh = collision;
    if (!mesh) return 0;
    if (use_cache) {
        return TraceTerrainSectorPlanesCached(tw, start, end, trace);
    }

    int hit = 0;
    float enter, exit;
    int updated;
    OGLTerrainCollisionPlane plane, hit_plane;
    OGLTerrainCollisionFace* face = mesh->faces.data;
    for (int i = 0; i < mesh->faces.count; ++i, ++face) {
        enter = -1.0f;
        exit = 1.0f;

        OGLTerrainCollisionPlane* p = &mesh->planes[face->plane_index];
        plane.normal[0] = p->normal[0];
        plane.normal[1] = p->normal[1];
        plane.normal[2] = p->normal[2];
        plane.distance = p->distance - (tw->offsets[p->sign_mask][1] * plane.normal[1]
                                      + tw->offsets[p->sign_mask][2] * plane.normal[2]
                                      + tw->offsets[p->sign_mask][0] * plane.normal[0]);
        plane.normal_table_index = p->normal_table_index;

        if (!ClipTraceIntervalAgainstPlane(plane.normal, start, end, &enter, &exit, &updated))
            continue;
        if (updated) {
            hit_plane = plane;
        }

        int j;
        for (j = 0; j < face->edge_count; ++j) {
            OGLTerrainCollisionPlane* ep = &mesh->planes[face->edge_plane_indices[j]];
            plane = *ep;
            plane.distance += (float)fabs(tw->offsets[ep->sign_mask][1] * plane.normal[1]
                                        + tw->offsets[ep->sign_mask][2] * plane.normal[2]
                                        + tw->offsets[ep->sign_mask][0] * plane.normal[0]);
            if (!ClipTraceIntervalAgainstPlane(plane.normal, start, end, &enter, &exit, &updated))
                break;
            if (updated) {
                hit_plane = plane;
            }
        }

        if (j >= face->edge_count && enter < exit && enter >= 0.0f && enter < trace->fraction) {
            trace->fraction = enter;
            trace->plane.normal[0] = hit_plane.normal[0];
            trace->plane.normal[1] = hit_plane.normal[1];
            trace->plane.normal[2] = hit_plane.normal[2];
            trace->plane.distance = hit_plane.distance;
            trace->plane.normal_table_index = (uchar)hit_plane.normal_table_index;
            hit = 1;
        }
    }
    return hit;
}
