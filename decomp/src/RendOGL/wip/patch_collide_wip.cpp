#include "ogl_patch.h"
#include "ogl_surface_elements.h"
#include "ogl_trace.h"

struct PatchWinding {
    int numpoints;
    float p[4][3];
};

struct PatchTrace {
    float pad_00[2];
    float fraction;
    float pad_0c[3];
    OGLPlane plane;
};

struct PatchTraceWork {
    float mins[3];
    float maxs[3];
    float pad_18[2];
    float offsets[8][3];
};

struct OGLPatchPlaneTable {
    float normal[3];
    float dist;
    uint signbits;
    int type;
};
typedef char CheckPatchPlaneTableSize[sizeof(OGLPatchPlaneTable) == 24 ? 1 : -1];

extern "C" {
extern OGLPatchPlaneTable g_aPatch_planes[2048];
extern int DAT_2044c778;
extern int DAT_2049c794;
extern OGLPatchCollisionFacet g_aPatch_facets[1024];
extern float g_aVec3_zero[3];
extern OGLPlane g_sPatchBestContactPlane;

int __stdcall FindOrAddPatchPlaneFromTriangle(float* v0, float* v1, float* v2);
int __stdcall ClipTraceIntervalAgainstPlane(float* plane, float* start, float* end,
                                            float* enterFrac, float* leaveFrac, int* getOut);
void* __cdecl memset(void*, int, uint);
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memset, memcpy)
double __cdecl sqrt(double);
double __cdecl fabs(double);
#pragma intrinsic(sqrt, fabs)
}

static inline void* PatchAllocZero(uint size) {
    if (!size) return 0;
    void* p = g_ppMemory_allocator->allocate(size, "malloc");
    memset(p, 0, size);
    return p;
}

static inline OGLPatchCollisionMesh* AllocPatchMesh() {
    OGLPatchCollisionMesh* m = (OGLPatchCollisionMesh*)g_ppMemory_allocator->allocate(sizeof(OGLPatchCollisionMesh), "malloc");
    if (!m) return 0;
    m->planes = 0;
    m->facets = 0;
    return m;
}

struct CCurvWorld {
    void* vtable;
    int c_active_windings;
    int c_peak_windings;
    int c_winding_allocs;
    int c_winding_points;
    int has_mismatch;
    float mismatch_quad[12];

    OGLWinding* AllocWinding(int points) {
        c_winding_allocs++;
        c_active_windings++;
        c_winding_points += points;
        if (c_active_windings > c_peak_windings)
            c_peak_windings = c_active_windings;
        return (OGLWinding*)PatchAllocZero(points * 12 + 0x34);
    }

    void FreeWinding(OGLWinding* w) {
        if (w->point_count == -0x21522153) {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "mfFreeWinding: freed a freed winding\n");
            return;
        }
        w->point_count = -0x21522153;
        c_active_windings--;
        if (w) g_ppMemory_allocator->free_allocation(w);
    }

    int ValidatePatchFacetWinding(OGLPatchCollisionFacet* facet);
    OGLWinding* CreateBaseWindingForPlane(float* normal, float dist);
    void ClipWindingAgainstPlane(OGLWinding** inout, float* normal, float dist, float epsilon);
    void SetPatchFacetBorderOrientation(OGLPatchCollisionFacet* facet, OGLPatchGrid* grid,
                                        int gridPlanes[129][129][2], int i, int j, int which);
    int AddPlaneToFacet(OGLPatchCollisionFacet* facet, float* plane);
    void AddPatchFacetBevelPlanes(OGLPatchCollisionFacet* facet);
    int edge_count_pad;
};

// 0x20035850: BaseWindingForPlane (Q3 cm_polylib.c)
OGLWinding* CCurvWorld::CreateBaseWindingForPlane(float* normal, float dist) {
        int i, x;
        float max = -32768.0f;
        x = -1;
        for (i = 0; i < 3; i++) {
            float v = (float)fabs(normal[i]);
            if (v > max) {
                x = i;
                max = v;
            }
        }
        if (x == -1)
            g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfBaseWindingForPlane: no axis found");

        float vup[3];
        vup[0] = g_aVec3_zero[0];
        vup[1] = g_aVec3_zero[1];
        vup[2] = g_aVec3_zero[2];
        switch (x) {
        case 0:
        case 1:
            vup[2] = 1.0f;
            break;
        case 2:
            vup[0] = 1.0f;
            break;
        }

        float v = vup[0] * normal[0] + vup[1] * normal[1] + vup[2] * normal[2];
        vup[0] += -v * normal[0];
        vup[1] += -v * normal[1];
        vup[2] += -v * normal[2];
        float len = (float)sqrt(vup[0] * vup[0] + vup[1] * vup[1] + vup[2] * vup[2]);
        if (len == 0.0f) {
            vup[0] = vup[1] = vup[2] = 0.0f;
        } else {
            float inv = 1.0f / len;
            vup[0] *= inv;
            vup[1] *= inv;
            vup[2] *= inv;
        }

        float org[3];
        org[0] = normal[0] * dist;
        org[1] = normal[1] * dist;
        org[2] = normal[2] * dist;

        float vright[3];
        vright[0] = vup[1] * normal[2] - vup[2] * normal[1];
        vright[1] = vup[2] * normal[0] - vup[0] * normal[2];
        vright[2] = vup[0] * normal[1] - vup[1] * normal[0];

        vup[0] *= 65535.0f;
        vup[1] *= 65535.0f;
        vup[2] *= 65535.0f;
        vright[0] *= 65535.0f;
        vright[1] *= 65535.0f;
        vright[2] *= 65535.0f;

        OGLWinding* w = AllocWinding(4);
        w->point_count = 4;
        w->points[0][0] = org[0] - vright[0] + vup[0];
        w->points[0][1] = org[1] - vright[1] + vup[1];
        w->points[0][2] = org[2] - vright[2] + vup[2];
        w->points[1][0] = org[0] + vright[0] + vup[0];
        w->points[1][1] = org[1] + vright[1] + vup[1];
        w->points[1][2] = org[2] + vright[2] + vup[2];
        w->points[2][0] = org[0] + vright[0] - vup[0];
        w->points[2][1] = org[1] + vright[1] - vup[1];
        w->points[2][2] = org[2] + vright[2] - vup[2];
        w->points[3][0] = org[0] - vright[0] - vup[0];
        w->points[3][1] = org[1] - vright[1] - vup[1];
        w->points[3][2] = org[2] - vright[2] - vup[2];
        return w;
    }

    // 0x20035bd0: ChopWindingInPlace (Q3 cm_polylib.c)
    void CCurvWorld::ClipWindingAgainstPlane(OGLWinding** inout, float* normal, float dist, float epsilon) {
        OGLWinding* in = *inout;
        float dists[68];
        int sides[68];
        int counts[3] = {0, 0, 0};
        int i;

        for (i = 0; i < in->point_count; i++) {
            float dot = in->points[i][0] * normal[0] + in->points[i][1] * normal[1] + in->points[i][2] * normal[2] - dist;
            dists[i] = dot;
            if (dot > epsilon)
                sides[i] = 0;
            else if (dot < -epsilon)
                sides[i] = 1;
            else
                sides[i] = 2;
            counts[sides[i]]++;
        }
        sides[i] = sides[0];
        dists[i] = dists[0];

        if (!counts[0]) {
            FreeWinding(in);
            *inout = 0;
            return;
        }
        if (!counts[1])
            return;

        int maxpts = in->point_count + 4;
        OGLWinding* f = AllocWinding(maxpts);
        for (i = 0; i < in->point_count; i++) {
            float* p1 = in->points[i];
            if (sides[i] == 2) {
                f->points[f->point_count][0] = p1[0];
                f->points[f->point_count][1] = p1[1];
                f->points[f->point_count][2] = p1[2];
                f->point_count++;
                continue;
            }
            if (sides[i] == 0) {
                f->points[f->point_count][0] = p1[0];
                f->points[f->point_count][1] = p1[1];
                f->points[f->point_count][2] = p1[2];
                f->point_count++;
            }
            if (sides[i + 1] == 2 || sides[i + 1] == sides[i])
                continue;
            float* p2 = in->points[(i + 1) % in->point_count];
            float dot = dists[i] / (dists[i] - dists[i + 1]);
            float mid[3];
            for (int j = 0; j < 3; j++) {
                if (normal[j] == 1.0f)
                    mid[j] = dist;
                else if (normal[j] == -1.0f)
                    mid[j] = -dist;
                else
                    mid[j] = p1[j] + dot * (p2[j] - p1[j]);
            }
            f->points[f->point_count][0] = mid[0];
            f->points[f->point_count][1] = mid[1];
            f->points[f->point_count][2] = mid[2];
            f->point_count++;
        }
        if (f->point_count > maxpts)
            g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfClipWinding: points exceeded estimate");
        if (f->point_count > 64)
            g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfClipWinding: MAX_POINTS_ON_WINDING");
        FreeWinding(in);
        *inout = f;
    }

    // 0x20033740: CM_SetBorderInward (Q3 cm_patch.c)
    void CCurvWorld::SetPatchFacetBorderOrientation(OGLPatchCollisionFacet* facet, OGLPatchGrid* grid,
                                        int gridPlanes[129][129][2], int i, int j, int which) {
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
            g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfSetBorderInward: bad parameter %i", which);
            numPoints = 0;
            break;
        }

        for (k = 0; k < facet->border_count; k++) {
            int front = 0, back = 0;
            for (l = 0; l < numPoints; l++) {
                int pi = facet->border_planes[k];
                if (pi != -1) {
                    float d = g_aPatch_planes[pi].normal[0] * points[l][0]
                            + g_aPatch_planes[pi].normal[1] * points[l][1]
                            + g_aPatch_planes[pi].normal[2] * points[l][2]
                            - g_aPatch_planes[pi].dist;
                    if (d > 0.1f) front++;
                    else if (d < -0.1f) back++;
                }
            }
            facet->border_inward[k] = 1;
            if (front && !back) {
                facet->border_inward[k] = 1;
            } else if (back && !front) {
                facet->border_inward[k] = 0;
            } else if (front && back) {
                g_pEngine_import->methods->log(g_pEngine_import, 3, "CCurvWorld::mfSetBorderInward: mixed plane sides\n");
                facet->border_inward[k] = 0;
                if (!has_mismatch) {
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
                } else {
                    facet->border_inward[k] = 1;
                }
            } else {
                facet->border_inward[k] = -1;
            }
        }
    }

    int CCurvWorld::AddPlaneToFacet(OGLPatchCollisionFacet* facet, float* plane) {
        int j;
        int flipped;
        if (ComparePatchPlanesWithFlip(g_aPatch_planes[facet->surface_plane_index].normal, plane, &flipped))
            return facet->surface_plane_index;
        for (j = 0; j < facet->border_count; j++) {
            if (ComparePatchPlanesWithFlip(g_aPatch_planes[facet->border_planes[j]].normal, plane, &flipped))
                return facet->border_planes[j];
        }
        if (facet->border_count > 26)
            g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfAddFacetBevels: too many borders");
        for (j = 0; j < DAT_2044c778; j++) {
            if (ComparePatchPlanesWithFlip(g_aPatch_planes[j].normal, plane, &flipped))
                break;
        }
        if (j == DAT_2044c778) {
            if (j == 2048)
                g_pEngine_import->methods->fatal(g_pEngine_import, "MAX_PATCH_PLANES");
            g_aPatch_planes[j].normal[0] = plane[0];
            g_aPatch_planes[j].normal[1] = plane[1];
            g_aPatch_planes[j].normal[2] = plane[2];
            g_aPatch_planes[j].dist = plane[3];
            uint mask = 0;
            for (int k = 0; k < 3; k++) {
                if (plane[k] < 0.0f) mask |= 1 << k;
            }
            g_aPatch_planes[j].signbits = mask;
            DAT_2044c778++;
            flipped = 0;
        }
        facet->border_planes[facet->border_count] = j;
        facet->border_flags[facet->border_count] = 0;
        facet->border_inward[facet->border_count] = flipped;
        facet->border_count++;
        return j;
    }

    // 0x20033b10: CM_AddFacetBevels (Q3 cm_patch.c)
    void CCurvWorld::AddPatchFacetBevelPlanes(OGLPatchCollisionFacet* facet) {
        int i, j, k, l;
        int axis, dir, order, flipped;
        float plane[4], d, newplane[4];
        OGLWinding* w;
        OGLWinding* w2;
        float mins[3], maxs[3];
        float vec[3], vec2[3];

        OGLPatchPlaneTable* p = &g_aPatch_planes[facet->surface_plane_index];
        plane[0] = p->normal[0];
        plane[1] = p->normal[1];
        plane[2] = p->normal[2];
        plane[3] = p->dist;
        w = CreateBaseWindingForPlane(plane, plane[3]);
        for (j = 0; j < facet->border_count && w; j++) {
            if (facet->border_planes[j] == facet->surface_plane_index)
                continue;
            OGLPatchPlaneTable* bp = &g_aPatch_planes[facet->border_planes[j]];
            plane[0] = bp->normal[0];
            plane[1] = bp->normal[1];
            plane[2] = bp->normal[2];
            plane[3] = bp->dist;
            if (!facet->border_inward[j]) {
                plane[0] = g_aVec3_zero[0] - plane[0];
                plane[1] = g_aVec3_zero[1] - plane[1];
                plane[2] = g_aVec3_zero[2] - plane[2];
                plane[3] = -plane[3];
            }
            ClipWindingAgainstPlane(&w, plane, plane[3], 0.1f);
        }
        if (!w) return;

        ComputeWindingBounds(w, mins, maxs);

        for (axis = 0; axis < 3; axis++) {
            for (dir = -1; dir <= 1; dir += 2) {
                plane[0] = plane[1] = plane[2] = 0.0f;
                plane[axis] = (float)dir;
                plane[3] = (dir == 1) ? maxs[axis] : -mins[axis];
                if (ComparePatchPlanesWithFlip(g_aPatch_planes[facet->surface_plane_index].normal, plane, &flipped))
                    continue;
                for (j = 0; j < facet->border_count; j++) {
                    if (ComparePatchPlanesWithFlip(g_aPatch_planes[facet->border_planes[j]].normal, plane, &flipped))
                        break;
                }
                if (j < facet->border_count)
                    continue;
                AddPlaneToFacet(facet, plane);
            }
        }

        for (i = 0; i < w->point_count; i++) {
            j = (i + 1) % w->point_count;
            vec[0] = w->points[i][0] - w->points[j][0];
            vec[1] = w->points[i][1] - w->points[j][1];
            vec[2] = w->points[i][2] - w->points[j][2];
            float len = (float)sqrt(vec[0] * vec[0] + vec[1] * vec[1] + vec[2] * vec[2]);
            if (len != 0.0f) {
                float inv = 1.0f / len;
                vec[0] *= inv;
                vec[1] *= inv;
                vec[2] *= inv;
            }
            if (len < 0.5f)
                continue;
            for (j = 0; j < 3; j++) {
                if (fabs(vec[j] - 1.0f) < 0.0001f) {
                    vec[0] = vec[1] = vec[2] = 0.0f;
                    vec[j] = 1.0f;
                    break;
                }
                if (fabs(vec[j] + 1.0f) < 0.0001f) {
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
                for (dir = -1; dir <= 1; dir += 2) {
                    vec2[0] = vec2[1] = vec2[2] = 0.0f;
                    vec2[axis] = (float)dir;
                    plane[0] = vec2[1] * vec[2] - vec2[2] * vec[1];
                    plane[1] = vec2[2] * vec[0] - vec2[0] * vec[2];
                    plane[2] = vec2[0] * vec[1] - vec2[1] * vec[0];
                    float plen = (float)sqrt(plane[0] * plane[0] + plane[1] * plane[1] + plane[2] * plane[2]);
                    if (plen != 0.0f) {
                        float inv = 1.0f / plen;
                        plane[0] *= inv;
                        plane[1] *= inv;
                        plane[2] *= inv;
                    }
                    if (plen < 0.5f)
                        continue;
                    plane[3] = plane[0] * w->points[i][0] + plane[1] * w->points[i][1] + plane[2] * w->points[i][2];
                    for (k = 0; k < w->point_count; k++) {
                        d = plane[0] * w->points[k][0] + plane[1] * w->points[k][1] + plane[2] * w->points[k][2] - plane[3];
                        if (d > 0.1f) break;
                    }
                    if (k < w->point_count)
                        continue;
                    if (ComparePatchPlanesWithFlip(g_aPatch_planes[facet->surface_plane_index].normal, plane, &flipped))
                        continue;
                    for (l = 0; l < facet->border_count; l++) {
                        if (ComparePatchPlanesWithFlip(g_aPatch_planes[facet->border_planes[l]].normal, plane, &flipped))
                            break;
                    }
                    if (l < facet->border_count)
                        continue;
                    int idx = AddPlaneToFacet(facet, plane);
                    for (order = 0; order < facet->border_count - 1; order++) {
                        if (facet->border_planes[order] == idx)
                            g_pEngine_import->methods->log(g_pEngine_import, 3, "bevel plane already used\n");
                    }
                    w2 = AllocWinding(w->point_count);
                    memcpy(w2, w, w->point_count * 12 + 0x34);
                    OGLPatchPlaneTable* bp = &g_aPatch_planes[idx];
                    newplane[0] = bp->normal[0];
                    newplane[1] = bp->normal[1];
                    newplane[2] = bp->normal[2];
                    newplane[3] = bp->dist;
                    if (!facet->border_inward[facet->border_count - 1]) {
                        newplane[0] = g_aVec3_zero[0] - newplane[0];
                        newplane[1] = g_aVec3_zero[1] - newplane[1];
                        newplane[2] = g_aVec3_zero[2] - newplane[2];
                        newplane[3] = -newplane[3];
                    }
                    ClipWindingAgainstPlane(&w2, newplane, newplane[3], 0.1f);
                    if (!w2)
                        g_pEngine_import->methods->log(g_pEngine_import, 9, "CCurvWorld::mfAddFacetBevels: invalid bevel\n");
                    else
                        FreeWinding(w2);
                }
            }
        }

        FreeWinding(w);
        facet->border_planes[facet->border_count] = facet->surface_plane_index;
        facet->border_flags[facet->border_count] = 0;
        facet->border_inward[facet->border_count] = 1;
        facet->border_count++;
    }

static inline int GridPlaneIdx(OGLPatchGrid* grid, int gridPlanes[129][129][2], int i, int j, int tri) {
    int p = gridPlanes[i][j][tri];
    if (p != -1) return p;
    p = gridPlanes[i][j][!tri];
    if (p != -1) return p;
    g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfGridPlane unresolved");
    return -1;
}

extern "C" {
// 0x20034880: CM_EdgePlaneNum (Q3 cm_patch.c)
int __stdcall FindPatchGridEdgePlane(OGLPatchGrid* grid, int gridPlanes[129][129][2], int i, int j, int k) {
    float* p1;
    float* p2;
    float up[3];
    int p;

    switch (k) {
    case 0:
        p1 = grid->points[i][j];
        p2 = grid->points[i + 1][j];
        p = GridPlaneIdx(grid, gridPlanes, i, j, 0);
        break;
    case 1:
        p1 = grid->points[i + 1][j];
        p2 = grid->points[i + 1][j + 1];
        p = GridPlaneIdx(grid, gridPlanes, i, j, 0);
        break;
    case 2:
        p1 = grid->points[i][j + 1];
        p2 = grid->points[i + 1][j + 1];
        p = GridPlaneIdx(grid, gridPlanes, i, j, 1);
        break;
    case 3:
        p1 = grid->points[i][j];
        p2 = grid->points[i][j + 1];
        p = GridPlaneIdx(grid, gridPlanes, i, j, 1);
        break;
    case 4:
        p1 = grid->points[i + 1][j + 1];
        p2 = grid->points[i][j];
        p = GridPlaneIdx(grid, gridPlanes, i, j, 0);
        break;
    case 5:
        p1 = grid->points[i][j];
        p2 = grid->points[i + 1][j + 1];
        p = GridPlaneIdx(grid, gridPlanes, i, j, 0);
        break;
    default:
        g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfEdgePlaneNum: bad type");
        return -1;
    }

    up[0] = p1[0] + g_aPatch_planes[p].normal[0] * 4096.0f;
    up[1] = p1[1] + g_aPatch_planes[p].normal[1] * 4096.0f;
    up[2] = p1[2] + g_aPatch_planes[p].normal[2] * 4096.0f;
    return FindOrAddPatchPlaneFromTriangle(p1, p2, up);
}

// 0x20033190: CM_PatchCollideFromGrid (Q3 cm_patch.c)
void __stdcall BuildPatchCollisionFacets(OGLPatchGrid* grid, OGLPatchCollisionMesh* pf) {
    int i, j;
    int gridPlanes[129][129][2];
    CCurvWorld cw;

    DAT_2044c778 = 0;
    DAT_2049c794 = 0;

    for (i = 0; i < grid->width - 1; i++) {
        for (j = 0; j < grid->height - 1; j++) {
            float* p1 = grid->points[i][j];
            float* p2 = grid->points[i + 1][j];
            float* p3 = grid->points[i + 1][j + 1];
            float* p4 = grid->points[i][j + 1];
            gridPlanes[i][j][0] = FindOrAddPatchPlaneFromTriangle(p1, p2, p3);
            gridPlanes[i][j][1] = FindOrAddPatchPlaneFromTriangle(p3, p4, p1);
        }
    }

    for (i = 0; i < grid->width - 1; i++) {
        for (j = 0; j < grid->height - 1; j++) {
            int borders[4];
            int noAdjust[4];

            borders[0] = -1;
            if (j > 0) borders[0] = gridPlanes[i][j - 1][1];
            else if (grid->wrap_height) borders[0] = gridPlanes[i][grid->height - 2][1];
            noAdjust[0] = (borders[0] == gridPlanes[i][j][0]);
            if (borders[0] == -1 || noAdjust[0])
                borders[0] = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 0);

            borders[2] = -1;
            if (j < grid->height - 2) borders[2] = gridPlanes[i][j + 1][0];
            else if (grid->wrap_height) borders[2] = gridPlanes[i][0][0];
            noAdjust[2] = (borders[2] == gridPlanes[i][j][1]);
            if (borders[2] == -1 || noAdjust[2])
                borders[2] = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 2);

            borders[3] = -1;
            if (i > 0) borders[3] = gridPlanes[i - 1][j][1];
            else if (grid->wrap_width) borders[3] = gridPlanes[grid->width - 2][j][1];
            noAdjust[3] = (borders[3] == gridPlanes[i][j][1]);
            if (borders[3] == -1 || noAdjust[3])
                borders[3] = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 3);

            borders[1] = -1;
            if (i < grid->width - 2) borders[1] = gridPlanes[i + 1][j][0];
            else if (grid->wrap_width) borders[1] = gridPlanes[0][j][0];
            noAdjust[1] = (borders[1] == gridPlanes[i][j][0]);
            if (borders[1] == -1 || noAdjust[1])
                borders[1] = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 1);

            if (DAT_2049c794 == 1024)
                g_pEngine_import->methods->fatal(g_pEngine_import, "MAX_FACETS");
            OGLPatchCollisionFacet* facet = &g_aPatch_facets[DAT_2049c794];
            memset(facet, 0, sizeof(*facet));

            if (gridPlanes[i][j][0] == gridPlanes[i][j][1]) {
                if (gridPlanes[i][j][0] == -1) continue;
                facet->surface_plane_index = gridPlanes[i][j][0];
                facet->border_planes[0] = borders[0];
                facet->border_planes[1] = borders[1];
                facet->border_planes[2] = borders[2];
                facet->border_planes[3] = borders[3];
                facet->border_flags[0] = noAdjust[0];
                facet->border_flags[1] = noAdjust[1];
                facet->border_flags[2] = noAdjust[2];
                facet->border_flags[3] = noAdjust[3];
                facet->border_count = 4;
                cw.SetPatchFacetBorderOrientation(facet, grid, gridPlanes, i, j, -1);
                if (cw.ValidatePatchFacetWinding(facet)) {
                    cw.AddPatchFacetBevelPlanes(facet);
                    DAT_2049c794++;
                }
            } else {
                facet->surface_plane_index = gridPlanes[i][j][0];
                facet->border_planes[0] = borders[0];
                facet->border_planes[1] = borders[1];
                facet->border_planes[2] = gridPlanes[i][j][1];
                facet->border_flags[0] = noAdjust[0];
                facet->border_flags[1] = noAdjust[1];
                facet->border_count = 3;
                if (facet->border_planes[2] == -1) {
                    facet->border_planes[2] = borders[2];
                    if (facet->border_planes[2] == -1)
                        facet->border_planes[2] = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 4);
                }
                cw.SetPatchFacetBorderOrientation(facet, grid, gridPlanes, i, j, 0);
                if (cw.ValidatePatchFacetWinding(facet)) {
                    cw.AddPatchFacetBevelPlanes(facet);
                    DAT_2049c794++;
                }

                if (DAT_2049c794 == 1024)
                    g_pEngine_import->methods->fatal(g_pEngine_import, "MAX_FACETS");
                facet = &g_aPatch_facets[DAT_2049c794];
                memset(facet, 0, sizeof(*facet));
                facet->surface_plane_index = gridPlanes[i][j][1];
                facet->border_planes[0] = borders[2];
                facet->border_planes[1] = borders[3];
                facet->border_planes[2] = gridPlanes[i][j][0];
                facet->border_flags[0] = noAdjust[2];
                facet->border_flags[1] = noAdjust[3];
                facet->border_count = 3;
                if (facet->border_planes[2] == -1) {
                    facet->border_planes[2] = borders[0];
                    if (facet->border_planes[2] == -1)
                        facet->border_planes[2] = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 5);
                }
                cw.SetPatchFacetBorderOrientation(facet, grid, gridPlanes, i, j, 1);
                if (cw.ValidatePatchFacetWinding(facet)) {
                    cw.AddPatchFacetBevelPlanes(facet);
                    DAT_2049c794++;
                }
            }
        }
    }

    pf->plane_count = DAT_2044c778;
    pf->facet_count = DAT_2049c794;
    pf->facets = (OGLPatchCollisionFacet*)g_ppMemory_allocator->allocate(DAT_2049c794 * sizeof(OGLPatchCollisionFacet), "malloc");
    memcpy(pf->facets, g_aPatch_facets, DAT_2049c794 * sizeof(OGLPatchCollisionFacet));
    pf->planes = (OGLTerrainCollisionPlane*)g_ppMemory_allocator->allocate(DAT_2044c778 * sizeof(OGLTerrainCollisionPlane), "malloc");
    memcpy(pf->planes, g_aPatch_planes, DAT_2044c778 * sizeof(OGLTerrainCollisionPlane));
}

// 0x20034fb0: CM_TraceThroughPatchCollide (Q3 cm_patch.c cached path)
void __stdcall TracePatchFacetsCached(PatchTraceWork* tw, float* start, float* end,
                                      PatchTrace* trace, OGLPatchCollisionMesh* pc) {
    int i, j;
    int sides[2048];
    float fracs[2048];

    OGLPatchPlaneTable* p = (OGLPatchPlaneTable*)pc->planes;
    for (i = 0; i < pc->plane_count; i++, p++) {
        float offset = tw->offsets[p->signbits][0] * p->normal[0]
                     + tw->offsets[p->signbits][1] * p->normal[1]
                     + tw->offsets[p->signbits][2] * p->normal[2];
        float d1 = start[0] * p->normal[0] + start[1] * p->normal[1] + start[2] * p->normal[2] - p->dist + offset;
        float d2 = end[0] * p->normal[0] + end[1] * p->normal[1] + end[2] * p->normal[2] - p->dist + offset;
        sides[i] = (d1 > 0.0f) ? 1 : 0;
        if (d1 == d2) {
            fracs[i] = 99999.0f;
        } else {
            float f = d1 / (d1 - d2);
            fracs[i] = (f <= 0.0f) ? 99999.0f : f;
        }
    }

    OGLPatchCollisionFacet* facet = pc->facets;
    for (i = 0; i < pc->facet_count; i++, facet++) {
        int si = facet->surface_plane_index;
        if (!sides[si]) continue;
        float f = fracs[si];
        if (f < 0.0f || f > trace->fraction) continue;
        for (j = 0; j < facet->border_count; j++) {
            int bi = facet->border_planes[j];
            if (sides[bi] == facet->border_inward[j]) {
                if (fracs[bi] < f) break;
            } else {
                if (fracs[bi] > f) break;
            }
        }
        if (j == facet->border_count) {
            p = (OGLPatchPlaneTable*)pc->planes + si;
            float offset = tw->offsets[p->signbits][0] * p->normal[0]
                         + tw->offsets[p->signbits][1] * p->normal[1]
                         + tw->offsets[p->signbits][2] * p->normal[2];
            float d1 = start[0] * p->normal[0] + start[1] * p->normal[1] + start[2] * p->normal[2] - p->dist + offset;
            float d2 = end[0] * p->normal[0] + end[1] * p->normal[1] + end[2] * p->normal[2] - p->dist + offset;
            float frac = (d1 - 0.125f) / (d1 - d2);
            if (frac < 0.0f) frac = 0.0f;
            trace->fraction = frac;
            trace->plane.normal[0] = p->normal[0];
            trace->plane.normal[1] = p->normal[1];
            trace->plane.normal[2] = p->normal[2];
            trace->plane.distance = p->dist;
            trace->plane.normal_table_index = (uchar)p->type;
        }
    }
}

// 0x20035520: CM_PositionTestInPatchCollide (Q3 cm_patch.c)
int __stdcall TestBoxAgainstPatchCollision(PatchTraceWork* tw, float* origin,
                                           OGLPatchCollisionMesh* pc,
                                           OGLPlane** out_best_plane, float* out_best_depth) {
    int i, j;
    int sides[2048];

    if (!pc) return 0;
    for (i = 0; i < 3; i++) {
        if (pc->mins[i] > tw->maxs[i]) return 0;
        if (pc->maxs[i] < tw->mins[i]) return 0;
    }

    OGLPatchPlaneTable* planes = (OGLPatchPlaneTable*)pc->planes;
    for (i = 0; i < pc->plane_count; i++) {
        OGLPatchPlaneTable* p = &planes[i];
        float d = origin[0] * p->normal[0] + origin[1] * p->normal[1] + origin[2] * p->normal[2] - p->dist;
        float offset = (float)fabs(tw->offsets[p->signbits][0] * p->normal[0]
                                 + tw->offsets[p->signbits][1] * p->normal[1]
                                 + tw->offsets[p->signbits][2] * p->normal[2]);
        if (d < -offset)
            sides[i] = 0;
        else if (d > offset)
            sides[i] = 1;
        else
            sides[i] = 2;
    }

    OGLPatchCollisionFacet* facet = pc->facets;
    for (i = 0; i < pc->facet_count; i++, facet++) {
        if (sides[facet->surface_plane_index] != 2) continue;
        for (j = 0; j < facet->border_count; j++) {
            int bi = facet->border_planes[j];
            if (sides[bi] != 2 && sides[bi] != facet->border_inward[j])
                break;
        }
        if (j == facet->border_count) {
            if (out_best_plane && out_best_depth) {
                int best_idx = 0;
                float best_depth = -99999.0f;
                for (; i < pc->facet_count; i++, facet++) {
                    int si = facet->surface_plane_index;
                    if (sides[si] != 2) continue;
                    for (j = 0; j < facet->border_count; j++) {
                        if (sides[facet->border_planes[j]] == 1) break;
                    }
                    if (j == facet->border_count) {
                        OGLPatchPlaneTable* p = &planes[si];
                        float d = origin[0] * p->normal[0] + origin[1] * p->normal[1] + origin[2] * p->normal[2] - p->dist
                                - (float)fabs(tw->offsets[p->signbits][0] * p->normal[0]
                                            + tw->offsets[p->signbits][1] * p->normal[1]
                                            + tw->offsets[p->signbits][2] * p->normal[2]);
                        if (d <= 0.0f && d > best_depth) {
                            best_depth = d;
                            best_idx = si;
                        }
                    }
                }
                if (best_depth > -15.0f && (!*out_best_plane || best_depth > *out_best_depth)) {
                    OGLPatchPlaneTable* bp = &planes[best_idx];
                    g_sPatchBestContactPlane.normal[0] = bp->normal[0];
                    g_sPatchBestContactPlane.normal[1] = bp->normal[1];
                    g_sPatchBestContactPlane.normal[2] = bp->normal[2];
                    g_sPatchBestContactPlane.distance = bp->dist;
                    g_sPatchBestContactPlane.sign_bits = (uchar)bp->signbits;
                    g_sPatchBestContactPlane.normal_table_index = (uchar)bp->type;
                    *out_best_plane = &g_sPatchBestContactPlane;
                    *out_best_depth = best_depth;
                }
            }
            return 1;
        }
    }
    return 0;
}
}

struct OGLPatchCollideOwner : CCurvWorld {
    OGLPatchCollisionMesh* BuildPatchCollisionMesh(int width, int height, float* points);
};

// 0x20034c20: CM_GeneratePatchCollide (Q3 cm_patch.c)
OGLPatchCollisionMesh* OGLPatchCollideOwner::BuildPatchCollisionMesh(int width, int height, float* points) {
        try {
            if (width <= 2 || height <= 2 || !points)
                g_pEngine_import->methods->fatal(g_pEngine_import, "BuildPatchCollisionMesh: bad params");
            if (!(width & 1) || !(height & 1))
                g_pEngine_import->methods->fatal(g_pEngine_import, "BuildPatchCollisionMesh: even size");
            if (width > 129 || height > 129)
                g_pEngine_import->methods->fatal(g_pEngine_import, "BuildPatchCollisionMesh: too big");

            OGLPatchGrid grid;
            grid.width = width;
            grid.height = height;
            grid.wrap_height = 0;
            for (int i = 0; i < width; i++) {
                for (int j = 0; j < height; j++) {
                    float* src = points + (j * width + i) * 3;
                    grid.points[i][j][0] = src[0];
                    grid.points[i][j][1] = src[1];
                    grid.points[i][j][2] = src[2];
                }
            }

            int j;
            for (j = 0; j < height; j++) {
                int k;
                for (k = 0; k < 3; k++) {
                    float d = grid.points[0][j][k] - grid.points[width - 1][j][k];
                    if (d < -0.1f || d > 0.1f) break;
                }
                if (k != 3) break;
            }
            grid.wrap_width = (j == height);

            SubdividePatchCollisionGridRows(&grid);
            RemoveCoincidentPatchGridRows(&grid);
            TransposePatchCollisionGrid(&grid);

            for (j = 0; j < grid.height; j++) {
                int k;
                for (k = 0; k < 3; k++) {
                    float d = grid.points[0][j][k] - grid.points[grid.width - 1][j][k];
                    if (d < -0.1f || d > 0.1f) break;
                }
                if (k != 3) break;
            }
            grid.wrap_width = (j == grid.height);

            SubdividePatchCollisionGridRows(&grid);
            RemoveCoincidentPatchGridRows(&grid);

            OGLPatchCollisionMesh* pf = AllocPatchMesh();
            pf->mins[0] = pf->mins[1] = pf->mins[2] = 99999.0f;
            pf->maxs[0] = pf->maxs[1] = pf->maxs[2] = -99999.0f;
            for (int i2 = 0; i2 < grid.width; i2++) {
                for (int j2 = 0; j2 < grid.height; j2++) {
                    for (int k = 0; k < 3; k++) {
                        float v = grid.points[i2][j2][k];
                        if (v < pf->mins[k]) pf->mins[k] = v;
                        if (v > pf->maxs[k]) pf->maxs[k] = v;
                    }
                }
            }
            edge_count_pad += (grid.height - 1) * (grid.width - 1);
            BuildPatchCollisionFacets(&grid, pf);
            pf->mins[0] -= 1.0f;
            pf->mins[1] -= 1.0f;
            pf->mins[2] -= 1.0f;
            pf->maxs[0] += 1.0f;
            pf->maxs[1] += 1.0f;
            pf->maxs[2] += 1.0f;
            return pf;
        } OGL_CATCH("CCurvWorld::mfGeneratePatchCollide")
    }

struct OGLPatchTraceOwner : OGLPatchCollisionMesh {
    void TracePatchCollisionFacets(PatchTraceWork* tw, float* start, float* end,
                                   PatchTrace* trace, OGLPatchCollisionMesh* pc, int use_cache);
};

// 0x20035260: CM_TraceThroughPatchCollide (Q3 cm_patch.c)
void OGLPatchTraceOwner::TracePatchCollisionFacets(PatchTraceWork* tw, float* start, float* end,
                                                   PatchTrace* trace, OGLPatchCollisionMesh* pc, int use_cache) {
        if (!pc) return;
        if (use_cache) {
            TracePatchFacetsCached(tw, start, end, trace, pc);
            return;
        }

        OGLPatchCollisionFacet* facet = pc->facets;
        for (int i = 0; i < pc->facet_count; i++, facet++) {
            float enterFrac = -1.0f;
            float leaveFrac = 1.0f;
            int hitnum = -1;
            int getout = 0;

            OGLPatchPlaneTable* p = (OGLPatchPlaneTable*)pc->planes + facet->surface_plane_index;
            float plane[4];
            plane[0] = p->normal[0];
            plane[1] = p->normal[1];
            plane[2] = p->normal[2];
            plane[3] = p->dist - (tw->offsets[p->signbits][0] * plane[0]
                                + tw->offsets[p->signbits][1] * plane[1]
                                + tw->offsets[p->signbits][2] * plane[2]);
            OGLPlane hitplane;
            uchar hit_type = (uchar)p->type;

            if (!ClipTraceIntervalAgainstPlane(plane, start, end, &enterFrac, &leaveFrac, &getout))
                continue;
            if (getout) {
                hitplane.normal[0] = plane[0];
                hitplane.normal[1] = plane[1];
                hitplane.normal[2] = plane[2];
                hitplane.distance = plane[3];
            }

            int j;
            for (j = 0; j < facet->border_count; j++) {
                OGLPatchPlaneTable* bp = (OGLPatchPlaneTable*)pc->planes + facet->border_planes[j];
                if (!facet->border_inward[j]) {
                    plane[0] = bp->normal[0];
                    plane[1] = bp->normal[1];
                    plane[2] = bp->normal[2];
                    plane[3] = bp->dist;
                } else {
                    plane[0] = -bp->normal[0];
                    plane[1] = -bp->normal[1];
                    plane[2] = -bp->normal[2];
                    plane[3] = -bp->dist;
                }
                plane[3] += (float)fabs(tw->offsets[bp->signbits][0] * plane[0]
                                      + tw->offsets[bp->signbits][1] * plane[1]
                                      + tw->offsets[bp->signbits][2] * plane[2]);
                if (!ClipTraceIntervalAgainstPlane(plane, start, end, &enterFrac, &leaveFrac, &getout))
                    break;
                if (getout) {
                    hitplane.normal[0] = plane[0];
                    hitplane.normal[1] = plane[1];
                    hitplane.normal[2] = plane[2];
                    hitplane.distance = plane[3];
                    hitnum = j;
                }
            }
            if (j < facet->border_count) continue;
            if (hitnum == facet->border_count - 1) continue;
            if (enterFrac < leaveFrac && enterFrac >= 0.0f && enterFrac < trace->fraction) {
                trace->fraction = enterFrac;
                trace->plane.normal[0] = hitplane.normal[0];
                trace->plane.normal[1] = hitplane.normal[1];
                trace->plane.normal[2] = hitplane.normal[2];
                trace->plane.distance = hitplane.distance;
                trace->plane.normal_table_index = hit_type;
            }
        }
    }
