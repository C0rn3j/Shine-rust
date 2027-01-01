#include "ogl_curv_world.h"

extern "C" {
extern OGLTerrainCollisionPlane g_aPatch_planes[2048];
extern int DAT_2044c778;
extern float g_aVec3_zero[3];
void* __cdecl memcpy(void*, const void*, uint);
double __cdecl sqrt(double);
double __cdecl fabs(double);
#pragma intrinsic(memcpy, sqrt, fabs)
}

static inline void* AllocatePatchCopy(uint size) {
    if (!size) return 0;
    return g_ppMemory_allocator->allocate(size, "malloc");
}

static inline float Normalize(float* v) {
    float length = (float)sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    if (length == 0) return 0;
    float inv = 1.0f / length;
    v[0] *= inv;
    v[1] *= inv;
    v[2] *= inv;
    return length;
}

inline OGLWinding* CCurvWorld::CopyWinding(OGLWinding* w) {
    winding_allocs++;
    winding_points += w->point_count;
    active_windings++;
    if (active_windings > peak_windings)
        peak_windings = active_windings;
    OGLWinding* w2 = (OGLWinding*)AllocatePatchCopy(w->point_count * 12 + 0x34);
    memcpy(w2, w, w->point_count * 12 + 0x34);
    return w2;
}

inline int CCurvWorld::FindBevelPlane(OGLTerrainCollisionPlane& plane, int* flipped) {
    int j;
    for (j = 0; j < DAT_2044c778; j++) {
        if (ComparePatchPlanesWithFlip(g_aPatch_planes[j].normal, plane.normal, flipped))
            return j;
    }
    if (j == 2048)
        g_pEngine_import->methods->fatal(g_pEngine_import, "MAX_PATCH_PLANES");
    g_aPatch_planes[j] = plane;
    uint mask = 0;
    for (int k = 0; k < 3; k++) {
        if (plane.normal[k] < 0.0f) mask |= 1 << k;
    }
    g_aPatch_planes[j].sign_mask = mask;
    DAT_2044c778++;
    *flipped = 0;
    return j;
}

// 0x20033740: CM_SetBorderInward (Q3 cm_patch.c)
void CCurvWorld::SetPatchFacetBorderOrientation(OGLPatchCollisionFacet* facet, OGLPatchGrid* grid,
                                    PatchGridPlanes gridPlanes, int i, int j, int which) {
    int k, l;
    float* points[4];
    int numPoints;

    switch (which) {
    case -1:
        points[0] = grid->points[i][j];
        points[1] = grid->points[i + 1][j];
        points[2] = grid->points[i + 1][j + 1];
        points[3] = grid->points[i][j + 1];
        numPoints = 4;
        break;
    case 0:
        points[0] = grid->points[i][j];
        points[1] = grid->points[i + 1][j];
        points[2] = grid->points[i + 1][j + 1];
        numPoints = 3;
        break;
    case 1:
        points[0] = grid->points[i + 1][j + 1];
        points[1] = grid->points[i][j + 1];
        points[2] = grid->points[i][j];
        numPoints = 3;
        break;
    default:
        g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfSetBorderInward: bad parameter %d", which);
        numPoints = 0;
        break;
    }

    for (k = 0; k < facet->border_count; k++) {
        int front = 0, back = 0;
        for (l = 0; l < numPoints; l++) {
            if (facet->border_planes[k] != -1) {
                float d = g_aPatch_planes[facet->border_planes[k]].normal[0] * points[l][0]
                        + g_aPatch_planes[facet->border_planes[k]].normal[1] * points[l][1]
                        + g_aPatch_planes[facet->border_planes[k]].normal[2] * points[l][2]
                        - g_aPatch_planes[facet->border_planes[k]].distance;
                if (d > 0.1) front++;
                else if (d < -0.1) back++;
            }
        }
        if (front) {
            if (back) {
                g_pEngine_import->methods->log(g_pEngine_import, 3, "CCurvWorld::mfSetBorderInward: mixed plane sides");
                facet->border_inward[k] = 0;
                if (!has_mismatch) {
                    // Only the first mixed border records the quad and stays outward.
                    has_mismatch = 1;
                    mismatch_quad[0] = grid->points[i][j][0];
                    mismatch_quad[1] = grid->points[i][j][1];
                    mismatch_quad[2] = grid->points[i][j][2];
                    mismatch_quad[3] = grid->points[i + 1][j][0];
                    mismatch_quad[4] = grid->points[i + 1][j][1];
                    mismatch_quad[5] = grid->points[i + 1][j][2];
                    mismatch_quad[6] = grid->points[i + 1][j + 1][0];
                    mismatch_quad[7] = grid->points[i + 1][j + 1][1];
                    mismatch_quad[8] = grid->points[i + 1][j + 1][2];
                    mismatch_quad[9] = grid->points[i][j + 1][0];
                    mismatch_quad[10] = grid->points[i][j + 1][1];
                    mismatch_quad[11] = grid->points[i][j + 1][2];
                    continue;
                }
            }
            facet->border_inward[k] = 1;
        } else if (back) {
            facet->border_inward[k] = 0;
        } else {
            facet->border_inward[k] = -1;
        }
    }
}
// 0x20033b10: CM_AddFacetBevels (Q3 cm_patch.c)
void CCurvWorld::AddPatchFacetBevelPlanes(OGLPatchCollisionFacet* facet) {
    int i, j, k, l;
    int axis, dir, order, flipped;
    float d;
    OGLTerrainCollisionPlane plane, newplane;
    OGLWinding* w;
    OGLWinding* w2;
    float mins[3], maxs[3];
    float vec[3], vec2[3];

    plane = g_aPatch_planes[facet->surface_plane_index];
    w = CreateBaseWindingForPlane(plane.normal, plane.distance);
    for (j = 0; j < facet->border_count && w; j++) {
        if (facet->border_planes[j] == facet->surface_plane_index)
            continue;
        plane = g_aPatch_planes[facet->border_planes[j]];
        if (!facet->border_inward[j]) {
            plane.normal[0] = g_aVec3_zero[0] - plane.normal[0];
            plane.normal[1] = g_aVec3_zero[1] - plane.normal[1];
            plane.normal[2] = g_aVec3_zero[2] - plane.normal[2];
            plane.distance = -plane.distance;
        }
        ClipWindingAgainstPlane(&w, plane.normal, plane.distance, 0.1f);
    }
    if (!w) return;

    ComputeWindingBounds(w, mins, maxs);

    for (axis = 0; axis < 3; axis++) {
        for (dir = -1; dir <= 1; dir += 2) {
            plane.normal[0] = plane.normal[1] = plane.normal[2] = 0.0f;
            plane.normal[axis] = (float)dir;
            plane.distance = (dir == 1) ? maxs[axis] : -mins[axis];
            if (ComparePatchPlanesWithFlip(g_aPatch_planes[facet->surface_plane_index].normal, plane.normal, &flipped))
                continue;
            for (j = 0; j < facet->border_count; j++) {
                if (ComparePatchPlanesWithFlip(g_aPatch_planes[facet->border_planes[j]].normal, plane.normal, &flipped))
                    break;
            }
            if (j != facet->border_count)
                continue;
            if (facet->border_count > 26)
                g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfAddFacetBevels: too many bevels\n");
            facet->border_planes[facet->border_count] = FindBevelPlane(plane, &flipped);
            facet->border_flags[facet->border_count] = 0;
            facet->border_inward[facet->border_count] = flipped;
            facet->border_count++;
        }
    }

    for (i = 0; i < w->point_count; i++) {
        j = (i + 1) % w->point_count;
        vec[0] = w->points[i][0] - w->points[j][0];
        vec[1] = w->points[i][1] - w->points[j][1];
        vec[2] = w->points[i][2] - w->points[j][2];
        if (Normalize(vec) < 0.5)
            continue;
        for (j = 0; j < 3; j++) {
            if (fabs(vec[j] - 1.0f) < 0.0001) {
                vec[0] = vec[1] = vec[2] = 0.0f;
                vec[j] = 1.0f;
                break;
            }
            if (fabs(vec[j] + 1.0f) < 0.0001) {
                vec[0] = vec[1] = vec[2] = 0.0f;
                vec[j] = -1.0f;
                break;
            }
        }
        for (j = 0; j < 3; j++) {
            if (vec[j] == -1.0f || vec[j] == 1.0f)
                break;
        }
        if (j < 3)
            continue;

        for (axis = 0; axis < 3; axis++) {
            // Unlike the axial pass this also tests zero, rejected by Normalize.
            for (dir = -1; dir <= 1; dir++) {
                vec2[0] = vec2[1] = vec2[2] = 0.0f;
                vec2[axis] = (float)dir;
                plane.normal[0] = vec[1] * vec2[2] - vec[2] * vec2[1];
                plane.normal[1] = vec[2] * vec2[0] - vec[0] * vec2[2];
                plane.normal[2] = vec[0] * vec2[1] - vec[1] * vec2[0];
                if (Normalize(plane.normal) < 0.5)
                    continue;
                plane.distance = plane.normal[0] * w->points[i][0] + plane.normal[1] * w->points[i][1] + plane.normal[2] * w->points[i][2];
                for (k = 0; k < w->point_count; k++) {
                    d = plane.normal[0] * w->points[k][0] + plane.normal[1] * w->points[k][1] + plane.normal[2] * w->points[k][2] - plane.distance;
                    if (d > 0.1) break;
                }
                if (k < w->point_count)
                    continue;
                if (ComparePatchPlanesWithFlip(g_aPatch_planes[facet->surface_plane_index].normal, plane.normal, &flipped))
                    continue;
                for (l = 0; l < facet->border_count; l++) {
                    if (ComparePatchPlanesWithFlip(g_aPatch_planes[facet->border_planes[l]].normal, plane.normal, &flipped))
                        break;
                }
                if (l != facet->border_count)
                    continue;
                if (facet->border_count > 26)
                    g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfAddFacetBevels: too many bevels\n");
                facet->border_planes[facet->border_count] = FindBevelPlane(plane, &flipped);
                for (order = 0; order < facet->border_count; order++) {
                    if (facet->border_planes[order] == facet->border_planes[facet->border_count])
                        g_pEngine_import->methods->log(g_pEngine_import, 3, "bevel plane already used\n");
                }
                facet->border_flags[facet->border_count] = 0;
                facet->border_inward[facet->border_count] = flipped;
                w2 = CopyWinding(w);
                newplane = g_aPatch_planes[facet->border_planes[facet->border_count]];
                if (!facet->border_inward[facet->border_count]) {
                    newplane.normal[0] = g_aVec3_zero[0] - newplane.normal[0];
                    newplane.normal[1] = g_aVec3_zero[1] - newplane.normal[1];
                    newplane.normal[2] = g_aVec3_zero[2] - newplane.normal[2];
                    newplane.distance = -newplane.distance;
                }
                ClipWindingAgainstPlane(&w2, newplane.normal, newplane.distance, 0.1f);
                if (!w2)
                    g_pEngine_import->methods->log(g_pEngine_import, 9, "CCurvWorld::mfAddFacetBevels: invalid bevel\n");
                else {
                    FreeWinding(w2);
                    facet->border_count++;
                }
            }
        }
    }

    FreeWinding(w);
    facet->border_planes[facet->border_count] = facet->surface_plane_index;
    facet->border_flags[facet->border_count] = 0;
    facet->border_inward[facet->border_count] = 1;
    facet->border_count++;
}
