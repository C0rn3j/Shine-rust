#include "ogl_curv_world.h"
#include "../patch_alloc.inl"

struct PatchMesh : OGLPatchCollisionMesh {
    PatchMesh() { planes = 0; facets = 0; }
};

// 0x20035bd0: ChopWindingInPlace (Q3 cm_polylib.c)
void CCurvWorld::ClipWindingAgainstPlane(OGLWinding** inout, float* normal, float dist, float epsilon) {
    OGLWinding* in = *inout;
    float dists[68];
    int sides[68];
    int counts[3];
    counts[2] = 0;
    counts[1] = 0;
    counts[0] = 0;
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

// 0x20034c20: CM_GeneratePatchCollide (Q3 cm_patch.c)
OGLPatchCollisionMesh* CCurvWorld::BuildPatchCollisionMesh(int width, int height, float* points) {
        try {
            if (width <= 2 || height <= 2 || !points)
                g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfCreatePatchFacets: bad parameters (%i %i)\n", width, height);
            if (!(width & 1) || !(height & 1))
                g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfCreatePatchFacets: even sizes are invalid for beziers meshes (%i %i)\n", width, height);
            if (width > 129 || height > 129)
                g_pEngine_import->methods->fatal(g_pEngine_import, "CCurvWorld::mfCreatePatchFacets: source is > MAX_PGRID_SIZE\n", width, height);

            OGLPatchGrid grid;
            grid.width = width;
            grid.height = height;
            grid.wrap_width = 0;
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
                    if (d < -0.1 || d > 0.1) break;
                }
                if (k != 3) break;
            }
            grid.wrap_width = (j == height);

            SubdividePatchCollisionGridRows(&grid);
            RemoveCoincidentPatchGridRows(&grid);
            TransposePatchCollisionGrid(&grid);

            // The second pass retains the input dimensions and repeats the X test.
            for (j = 0; j < height; j++) {
                int k;
                for (k = 0; k < 3; k++) {
                    float d = grid.points[0][j][0] - grid.points[width - 1][j][0];
                    if (d < -0.1 || d > 0.1) break;
                }
                if (k != 3) break;
            }
            grid.wrap_width = (j == height);

            SubdividePatchCollisionGridRows(&grid);
            RemoveCoincidentPatchGridRows(&grid);

            OGLPatchCollisionMesh* pf = new PatchMesh;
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
            patch_blocks += (grid.height - 1) * (grid.width - 1);
            BuildPatchCollisionFacets(&grid, pf);
            pf->mins[0] -= 1.0f;
            pf->mins[1] -= 1.0f;
            pf->mins[2] -= 1.0f;
            pf->maxs[0] += 1.0f;
            pf->maxs[1] += 1.0f;
            pf->maxs[2] += 1.0f;
            return pf;
        } OGL_CATCH("CCurvWorld::mfCreatePatchFacets")
    }
