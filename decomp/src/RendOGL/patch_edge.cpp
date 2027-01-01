#include "ogl_curv_world.h"

extern "C" OGLTerrainCollisionPlane g_aPatch_planes[2048];

static inline void OffsetEdge(float* up, float* p1, const float* normal) {
    up[0] = p1[0] + normal[0] * 4.0f;
    up[1] = p1[1] + normal[1] * 4.0f;
    up[2] = p1[2] + normal[2] * 4.0f;
}

static inline int GridPlane(PatchGridPlanes planes, int i, int j, int tri) {
    if (planes[i][j][tri] != -1) return planes[i][j][tri];
    if (planes[i][j][1 - tri] == -1)
        g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfGridPlane unresolvable");
    return planes[i][j][1 - tri];
}

int CCurvWorld::FindPatchGridEdgePlane(OGLPatchGrid* grid, PatchGridPlanes planes, int i, int j, int k) {
    float *p1, *p2;
    float up[3];
    const float* normal;
    // The bad-type path follows the switch so VC6 shares the tail of cases 2, 1 and 5.
    switch (k) {
    case 0:
        normal = g_aPatch_planes[GridPlane(planes, i, j, 0)].normal;
        p1 = grid->points[i][j];
        p2 = grid->points[i + 1][j];
        OffsetEdge(up, p1, normal);
        return FindOrAddPatchPlaneFromTriangle(p1, p2, up);
    case 2:
        normal = g_aPatch_planes[GridPlane(planes, i, j, 1)].normal;
        p1 = grid->points[i][j + 1];
        p2 = grid->points[i + 1][j + 1];
        OffsetEdge(up, p1, normal);
        return FindOrAddPatchPlaneFromTriangle(p1, p2, up);
    case 3:
        normal = g_aPatch_planes[GridPlane(planes, i, j, 1)].normal;
        p1 = grid->points[i][j];
        p2 = grid->points[i][j + 1];
        OffsetEdge(up, p1, normal);
        // The offset is based on p1 even though this edge runs backwards.
        return FindOrAddPatchPlaneFromTriangle(p2, p1, up);
    case 1:
        normal = g_aPatch_planes[GridPlane(planes, i, j, 0)].normal;
        p1 = grid->points[i + 1][j];
        p2 = grid->points[i + 1][j + 1];
        OffsetEdge(up, p1, normal);
        return FindOrAddPatchPlaneFromTriangle(p1, p2, up);
    case 4:
        normal = g_aPatch_planes[GridPlane(planes, i, j, 0)].normal;
        p1 = grid->points[i + 1][j + 1];
        p2 = grid->points[i][j];
        OffsetEdge(up, p1, normal);
        return FindOrAddPatchPlaneFromTriangle(p1, p2, up);
    case 5:
        normal = g_aPatch_planes[GridPlane(planes, i, j, 0)].normal;
        p1 = grid->points[i][j];
        p2 = grid->points[i + 1][j + 1];
        OffsetEdge(up, p1, normal);
        return FindOrAddPatchPlaneFromTriangle(p1, p2, up);
    }
    g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfEdgePlaneNum: bad type");
    return -1;
}
