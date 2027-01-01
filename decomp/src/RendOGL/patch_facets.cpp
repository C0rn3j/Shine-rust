#include "ogl_curv_world.h"
extern "C" void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)

extern "C" {
extern OGLTerrainCollisionPlane g_aPatch_planes[2048];
extern int DAT_2044c778;
extern int DAT_2049c794;
extern OGLPatchCollisionFacet g_aPatch_facets[1024];
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memcpy)
}

// 0x20033190: CM_PatchCollideFromGrid (Q3 cm_patch.c)
void CCurvWorld::BuildPatchCollisionFacets(OGLPatchGrid* grid, OGLPatchCollisionMesh* pf) {
    int i, j;
    PatchGridPlanes gridPlanes;

    DAT_2044c778 = 0;
    DAT_2049c794 = 0;

    for (i = 0; i < grid->width - 1; i++) {
        for (j = 0; j < grid->height - 1; j++) {
            float* p1 = grid->points[i][j];
            float* p2 = grid->points[i + 1][j];
            float* p4 = grid->points[i][j + 1];
            gridPlanes[i][j][0] = FindOrAddPatchPlaneFromTriangle(p1, p2, grid->points[i + 1][j + 1]);
            gridPlanes[i][j][1] = FindOrAddPatchPlaneFromTriangle(grid->points[i + 1][j + 1], p4, p1);
        }
    }

    for (i = 0; i < grid->width - 1; i++) {
        for (j = 0; j < grid->height - 1; j++) {
            int border0, border1, border2, border3;
            int noAdjust0, noAdjust1, noAdjust2, noAdjust3;

            border0 = -1;
            if (j > 0) border0 = gridPlanes[i][j - 1][1];
            else if (grid->wrap_height) border0 = gridPlanes[i][grid->height - 2][1];
            noAdjust0 = (border0 == gridPlanes[i][j][0]);
            if (border0 == -1 || noAdjust0)
                border0 = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 0);

            border2 = -1;
            if (j < grid->height - 2) border2 = gridPlanes[i][j + 1][0];
            else if (grid->wrap_height) border2 = gridPlanes[i][0][0];
            noAdjust2 = (border2 == gridPlanes[i][j][1]);
            if (border2 == -1 || noAdjust2)
                border2 = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 2);

            border3 = -1;
            if (i > 0) border3 = gridPlanes[i - 1][j][0];
            else if (grid->wrap_width) border3 = gridPlanes[grid->width - 2][j][0];
            noAdjust3 = (border3 == gridPlanes[i][j][1]);
            if (border3 == -1 || noAdjust3)
                border3 = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 3);

            // At the wrap boundary the DLL reads this cell's second triangle.
            border1 = -1;
            if (i < grid->width - 2) border1 = gridPlanes[i + 1][j][1];
            else if (grid->wrap_width) border1 = gridPlanes[i][j][1];
            noAdjust1 = (border1 == gridPlanes[i][j][0]);
            if (border1 == -1 || noAdjust1)
                border1 = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 1);

            if (DAT_2049c794 == 1024)
                g_pEngine_import->methods->fatal(g_pEngine_import, "MAX_PATCH_FACETS");
            OGLPatchCollisionFacet* facet = &g_aPatch_facets[DAT_2049c794];
            memset(facet, 0, sizeof(*facet));

            if (gridPlanes[i][j][0] == gridPlanes[i][j][1]) {
                // A failed quad ends this column; the triangle paths advance to the next cell.
                if (gridPlanes[i][j][0] == -1) break;
                facet->surface_plane_index = gridPlanes[i][j][0];
                facet->border_planes[0] = border0;
                facet->border_planes[1] = border1;
                facet->border_planes[2] = border2;
                facet->border_planes[3] = border3;
                facet->border_flags[0] = noAdjust0;
                facet->border_flags[1] = noAdjust1;
                facet->border_flags[2] = noAdjust2;
                facet->border_flags[3] = noAdjust3;
                facet->border_count = 4;
                SetPatchFacetBorderOrientation(facet, grid, gridPlanes, i, j, -1);
                if (!ValidatePatchFacetWinding(facet)) break;
                AddPatchFacetBevelPlanes(facet);
                DAT_2049c794++;
            } else {
                facet->surface_plane_index = gridPlanes[i][j][0];
                facet->border_planes[0] = border0;
                facet->border_planes[1] = border1;
                facet->border_planes[2] = gridPlanes[i][j][1];
                facet->border_flags[0] = noAdjust0;
                facet->border_flags[1] = noAdjust1;
                facet->border_count = 3;
                if (facet->border_planes[2] == -1) {
                    facet->border_planes[2] = border2;
                    if (facet->border_planes[2] == -1)
                        facet->border_planes[2] = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 4);
                }
                SetPatchFacetBorderOrientation(facet, grid, gridPlanes, i, j, 0);
                if (ValidatePatchFacetWinding(facet)) {
                    AddPatchFacetBevelPlanes(facet);
                    DAT_2049c794++;
                }

                if (DAT_2049c794 == 1024)
                    g_pEngine_import->methods->fatal(g_pEngine_import, "MAX_PATCH_FACETS");
                facet = &g_aPatch_facets[DAT_2049c794];
                memset(facet, 0, sizeof(*facet));
                facet->surface_plane_index = gridPlanes[i][j][1];
                facet->border_planes[0] = border2;
                facet->border_planes[1] = border3;
                facet->border_planes[2] = gridPlanes[i][j][0];
                facet->border_flags[0] = noAdjust2;
                facet->border_flags[1] = noAdjust3;
                facet->border_count = 3;
                if (facet->border_planes[2] == -1) {
                    facet->border_planes[2] = border0;
                    if (facet->border_planes[2] == -1)
                        facet->border_planes[2] = FindPatchGridEdgePlane(grid, gridPlanes, i, j, 5);
                }
                SetPatchFacetBorderOrientation(facet, grid, gridPlanes, i, j, 1);
                if (ValidatePatchFacetWinding(facet)) {
                    AddPatchFacetBevelPlanes(facet);
                    DAT_2049c794++;
                }
            }
        }
    }

    pf->plane_count = DAT_2044c778;
    pf->facet_count = DAT_2049c794;
    pf->facets = new OGLPatchCollisionFacet[DAT_2049c794];
    memcpy(pf->facets, g_aPatch_facets, DAT_2049c794 * sizeof(OGLPatchCollisionFacet));
    pf->planes = new OGLTerrainCollisionPlane[DAT_2044c778];
    memcpy(pf->planes, g_aPatch_planes, DAT_2044c778 * sizeof(OGLTerrainCollisionPlane));
}
