#include "ogl_curv_world.h"

extern "C" double __cdecl sqrt(double);
extern "C" double __cdecl fabs(double);

// Keep the full grid subscripts visible to VC6 for each component.
#define CopyPoint(from, to) { (to)[0] = (from)[0]; (to)[1] = (from)[1]; (to)[2] = (from)[2]; }

void CCurvWorld::TransposePatchCollisionGrid(OGLPatchGrid* grid) {
    int i, j;
    float temp[3];
    if (grid->width > grid->height) {
        for (i = 0; i < grid->height; ++i) {
            for (j = i + 1; j < grid->width; ++j) {
                if (j < grid->height) {
                    CopyPoint(grid->points[i][j], temp);
                    CopyPoint(grid->points[j][i], grid->points[i][j]);
                    CopyPoint(temp, grid->points[j][i]);
                } else {
                    CopyPoint(grid->points[j][i], grid->points[i][j]);
                }
            }
        }
    } else {
        for (i = 0; i < grid->width; ++i) {
            for (j = i + 1; j < grid->height; ++j) {
                if (j < grid->width) {
                    CopyPoint(grid->points[j][i], temp);
                    CopyPoint(grid->points[i][j], grid->points[j][i]);
                    CopyPoint(temp, grid->points[i][j]);
                } else {
                    CopyPoint(grid->points[i][j], grid->points[j][i]);
                }
            }
        }
    }
    int t = grid->width;
    grid->width = grid->height;
    grid->height = t;
    t = grid->wrap_height;
    grid->wrap_height = grid->wrap_width;
    grid->wrap_width = t;
}

static inline void Subdivide(float* a, float* b, float* c, float* left, float* middle, float* right) {
    for (int i = 0; i < 3; ++i) {
        left[i] = (a[i] + b[i]) * 0.5;
        right[i] = (b[i] + c[i]) * 0.5;
        middle[i] = (left[i] + right[i]) * 0.5;
    }
}

void CCurvWorld::SubdividePatchCollisionGridRows(OGLPatchGrid* grid) {
    float a[3], b[3], c[3];
    int i, j, k;
    for (i = 0; i < grid->width - 2; ) {
        for (j = 0; j < grid->height; ++j) {
            float linear[3], curved[3];
            for (int m = 0; m < 3; ++m)
                linear[m] = (grid->points[i][j][m] + grid->points[i+2][j][m]) * 0.5;
            for (m = 0; m < 3; ++m)
                curved[m] = ((grid->points[i][j][m] + grid->points[i+1][j][m]) +
                             (grid->points[i+1][j][m] + grid->points[i+2][j][m])) * 0.25;
            float x = curved[0] - linear[0];
            float y = curved[1] - linear[1];
            float z = curved[2] - linear[2];
            if ((float)sqrt(x*x + y*y + z*z) >= 16) break;
        }
        if (j == grid->height) {
            for (j = 0; j < grid->height; ++j)
                for (k = i + 2; k < grid->width; ++k)
                    CopyPoint(grid->points[k][j], grid->points[k-1][j]);
            --grid->width;
            ++i;
        } else {
            for (j = 0; j < grid->height; ++j) {
                CopyPoint(grid->points[i][j], a);
                CopyPoint(grid->points[i+1][j], b);
                CopyPoint(grid->points[i+2][j], c);
                for (k = grid->width - 1; k > i + 1; --k)
                    CopyPoint(grid->points[k][j], grid->points[k+2][j]);
                Subdivide(a, b, c, grid->points[i+1][j], grid->points[i+2][j], grid->points[i+3][j]);
            }
            grid->width += 2;
        }
    }
}

void CCurvWorld::RemoveCoincidentPatchGridRows(OGLPatchGrid* grid) {
    for (int i = 0; i < grid->width - 1; ++i) {
        for (int j = 0; j < grid->height; ++j) {
            float x = grid->points[i][j][0] - grid->points[i+1][j][0];
            if (x < -0.1 || x > 0.1) break;
            float y = grid->points[i][j][1] - grid->points[i+1][j][1];
            if (y < -0.1 || y > 0.1) break;
            float z = grid->points[i][j][2] - grid->points[i+1][j][2];
            if (z < -0.1 || z > 0.1) break;
        }
        if (j == grid->height) {
            for (j = 0; j < grid->height; ++j)
                for (int k = i + 2; k < grid->width; ++k)
                    CopyPoint(grid->points[k][j], grid->points[k-1][j]);
            --grid->width;
            --i;
        }
    }
}

int CCurvWorld::ComparePatchPlanesWithFlip(float* a, float* b, int* flipped) {
    if (fabs(a[0] - b[0]) < 0.0001 && fabs(a[1] - b[1]) < 0.0001 &&
        fabs(a[2] - b[2]) < 0.0001 && fabs(a[3] - b[3]) < 0.02) {
        *flipped = 0;
        return 1;
    }
    float normal[3];
    normal[0] = -b[0];
    normal[1] = -b[1];
    normal[2] = -b[2];
    if (fabs(a[0] - normal[0]) < 0.0001 && fabs(a[1] - normal[1]) < 0.0001 &&
        fabs(a[2] - normal[2]) < 0.0001 && fabs(a[3] - -b[3]) < 0.02) {
        *flipped = 1;
        return 1;
    }
    return 0;
}

void CCurvWorld::ComputeWindingBounds(OGLWinding* winding, float* mins, float* maxs) {
    mins[0] = mins[1] = mins[2] = 99999;
    maxs[0] = maxs[1] = maxs[2] = -99999;
    for (int i = 0; i < winding->point_count; ++i) {
        for (int j = 0; j < 3; ++j) {
            float v = winding->points[i][j];
            if (v < mins[j]) mins[j] = v;
            if (v > maxs[j]) maxs[j] = v;
        }
    }
}
