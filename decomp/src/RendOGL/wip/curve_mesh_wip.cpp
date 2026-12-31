#include "ogl_surface_elements.h"
#include "ogl_cvars.h"

extern "C" {
void __stdcall AverageCurveVertexComponents(float* left, float* right, float* result);
void __stdcall TransposeCurveGrid65Stride(int width, int height, OGLCurveVertex grid[65][65]);
void* __cdecl memset(void*, int, uint);
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memset, memcpy)
double __cdecl sqrt(double);
#pragma intrinsic(sqrt)
}

static inline float CurveVecNormalize(float* v) {
    float length = (float)sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    if (length != 0.0f) {
        float ilength = 1.0f / length;
        v[0] *= ilength;
        v[1] *= ilength;
        v[2] *= ilength;
    }
    return length;
}

static inline void CurveVecCross(const float* v1, const float* v2, float* cross) {
    cross[0] = v1[1] * v2[2] - v1[2] * v2[1];
    cross[1] = v1[2] * v2[0] - v1[0] * v2[2];
    cross[2] = v1[0] * v2[1] - v1[1] * v2[0];
}

// 0x200a58c0: Q3 tr_curve.c neighbors[8][2]
static const int g_curveNeighbors[8][2] = {
    {0, 1}, {1, 1}, {1, 0}, {1, -1}, {0, -1}, {-1, -1}, {-1, 0}, {-1, 1}
};

extern "C" {
// 0x2004cc80: MakeMeshNormals (Q3 tr_curve.c)
void __stdcall ComputeCurveGridVertexNormals(int width, int height, OGLCurveVertex grid[65][65]) {
    int i, j, k, dist;
    float normal[3];
    float sum[3];
    int count;
    float base[3];
    float delta[3];
    int x, y;
    OGLCurveVertex* dv;
    float around[8][3];
    int good[8];
    int wrapWidth, wrapHeight;
    float len;

    wrapWidth = 0;
    for (i = 0; i < height; i++) {
        delta[0] = grid[i][0].components[0] - grid[i][width - 1].components[0];
        delta[1] = grid[i][0].components[1] - grid[i][width - 1].components[1];
        delta[2] = grid[i][0].components[2] - grid[i][width - 1].components[2];
        len = (float)sqrt(delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]);
        if (len > 1.0f)
            break;
    }
    wrapWidth = (i == height);

    wrapHeight = 0;
    for (i = 0; i < width; i++) {
        delta[0] = grid[0][i].components[0] - grid[height - 1][i].components[0];
        delta[1] = grid[0][i].components[1] - grid[height - 1][i].components[1];
        delta[2] = grid[0][i].components[2] - grid[height - 1][i].components[2];
        len = (float)sqrt(delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]);
        if (len > 1.0f)
            break;
    }
    wrapHeight = (i == width);

    for (i = 0; i < width; i++) {
        for (j = 0; j < height; j++) {
            count = 0;
            dv = &grid[j][i];
            base[0] = dv->components[0];
            base[1] = dv->components[1];
            base[2] = dv->components[2];
            for (k = 0; k < 8; k++) {
                around[k][0] = around[k][1] = around[k][2] = 0.0f;
                good[k] = 0;
                for (dist = 1; dist <= 3; dist++) {
                    x = i + g_curveNeighbors[k][0] * dist;
                    y = j + g_curveNeighbors[k][1] * dist;
                    if (wrapWidth) {
                        if (x < 0) x = width - 1 + x;
                        else if (x >= width) x = 1 + x - width;
                    }
                    if (wrapHeight) {
                        if (y < 0) y = height - 1 + y;
                        else if (y >= height) y = 1 + y - height;
                    }
                    if (x < 0 || x >= width || y < 0 || y >= height)
                        break;
                    delta[0] = grid[y][x].components[0] - base[0];
                    delta[1] = grid[y][x].components[1] - base[1];
                    delta[2] = grid[y][x].components[2] - base[2];
                    if (CurveVecNormalize(delta) != 0.0f) {
                        good[k] = 1;
                        around[k][0] = delta[0];
                        around[k][1] = delta[1];
                        around[k][2] = delta[2];
                        break;
                    }
                }
            }

            sum[0] = sum[1] = sum[2] = 0.0f;
            for (k = 0; k < 8; k++) {
                if (!good[k] || !good[(k + 1) & 7])
                    continue;
                CurveVecCross(around[(k + 1) & 7], around[k], normal);
                if (CurveVecNormalize(normal) == 0.0f)
                    continue;
                sum[0] += normal[0];
                sum[1] += normal[1];
                sum[2] += normal[2];
                count++;
            }
            len = (float)sqrt(sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]);
            if (len == 0.0f) {
                dv->components[7] = dv->components[8] = dv->components[9] = 0.0f;
            } else {
                float inv = 1.0f / len;
                dv->components[7] = sum[0] * inv;
                dv->components[8] = sum[1] * inv;
                dv->components[9] = sum[2] * inv;
            }
        }
    }
}

// 0x2004d0d0: R_CreateSurfaceGridMesh (Q3 tr_curve.c)
OGLCurveRenderElement* __stdcall CreateCurveRenderElementFromGrid(
    int width, int height, OGLCurveVertex ctrl[65][65], float errorTable[2][65]) {
    OGLCurveRenderElement* grid = new OGLCurveRenderElement();
    grid->vertices = (OGLCurveVertex*)g_ppMemory_allocator->allocate(width * height * sizeof(OGLCurveVertex), "malloc");
    grid->lod_errors[0] = (float*)g_ppMemory_allocator->allocate(width * sizeof(float), "malloc");
    memcpy(grid->lod_errors[0], errorTable[0], width * sizeof(float));
    grid->lod_errors[1] = (float*)g_ppMemory_allocator->allocate(height * sizeof(float), "malloc");
    memcpy(grid->lod_errors[1], errorTable[1], height * sizeof(float));
    grid->grid_size[1] = height;
    grid->grid_size[0] = width;
    grid->mins[0] = grid->mins[1] = grid->mins[2] = 99999.0f;
    grid->maxs[0] = grid->maxs[1] = grid->maxs[2] = -99999.0f;

    for (int i = 0; i < width; i++) {
        for (int j = 0; j < height; j++) {
            OGLCurveVertex* vert = &grid->vertices[j * width + i];
            for (int k = 0; k < 3; k++) {
                float v = ctrl[j][i].components[k];
                if (v < grid->mins[k]) grid->mins[k] = v;
                if (v > grid->maxs[k]) grid->maxs[k] = v;
            }
            *vert = ctrl[j][i];
        }
    }

    grid->center[0] = (grid->maxs[0] + grid->mins[0]) * 0.5f;
    grid->center[1] = (grid->maxs[1] + grid->mins[1]) * 0.5f;
    grid->center[2] = (grid->maxs[2] + grid->mins[2]) * 0.5f;
    float dx = grid->mins[0] - grid->center[0];
    float dy = grid->mins[1] - grid->center[1];
    float dz = grid->mins[2] - grid->center[2];
    grid->radius = (float)sqrt(dx * dx + dy * dy + dz * dz);
    grid->center_copy[0] = grid->center[0];
    grid->center_copy[1] = grid->center[1];
    grid->center_copy[2] = grid->center[2];
    grid->radius_copy = grid->radius;
    return grid;
}

// 0x2004d330: R_SubdividePatchToGrid (Q3 tr_curve.c)
OGLCurveRenderElement* __stdcall SubdivideCurvePatchToRenderElement(
    int width, int height, OGLCurveVertex* points) {
    try {
        int i, j, k, l;
        OGLCurveVertex prev, next, mid;
        float len, maxLen;
        int dir;
        int t;
        OGLCurveVertex ctrl[65][65];
        float errorTable[2][65];

        if (width < 3 || height < 3 || !(width & 1) || !(height & 1)) {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "SubdivideCurvePatchToRenderElement: bad dims\n");
            return 0;
        }

        for (i = 0; i < width; i++) {
            for (j = 0; j < height; j++) {
                ctrl[j][i] = points[j * width + i];
            }
        }

        for (dir = 0; dir < 2; dir++) {
            for (j = 0; j < 65; j++) {
                errorTable[dir][j] = 0.0f;
            }
            for (j = 0; j + 2 < width; j += 2) {
                maxLen = 0.0f;
                for (i = 0; i < height; i++) {
                    float midxyz[3];
                    float dirvec[3];
                    float projected[3];
                    for (k = 0; k < 3; k++) {
                        midxyz[k] = (ctrl[i][j].components[k] + ctrl[i][j + 1].components[k] * 2.0f + ctrl[i][j + 2].components[k]) * 0.25f;
                    }
                    dirvec[0] = ctrl[i][j + 2].components[0] - ctrl[i][j].components[0];
                    dirvec[1] = ctrl[i][j + 2].components[1] - ctrl[i][j].components[1];
                    dirvec[2] = ctrl[i][j + 2].components[2] - ctrl[i][j].components[2];
                    CurveVecNormalize(dirvec);
                    float d0 = midxyz[0] - ctrl[i][j].components[0];
                    float d1 = midxyz[1] - ctrl[i][j].components[1];
                    float d2 = midxyz[2] - ctrl[i][j].components[2];
                    float proj = d0 * dirvec[0] + d1 * dirvec[1] + d2 * dirvec[2];
                    projected[0] = d0 - proj * dirvec[0];
                    projected[1] = d1 - proj * dirvec[1];
                    projected[2] = d2 - proj * dirvec[2];
                    len = (float)sqrt(projected[0] * projected[0] + projected[1] * projected[1] + projected[2] * projected[2]);
                    if (len > maxLen)
                        maxLen = len;
                }
                if (maxLen < 0.1f) {
                    errorTable[dir][j + 1] = 999.0f;
                    continue;
                }
                if (width + 2 > 65 || maxLen <= g_cvar_r_CurveSubdivisions.numeric_value) {
                    errorTable[dir][j + 1] = 1.0f / maxLen;
                    continue;
                }
                errorTable[dir][j + 1] = 1.0f / maxLen;
                for (i = 0; i < height; i++) {
                    AverageCurveVertexComponents(ctrl[i][j].components, ctrl[i][j + 1].components, prev.components);
                    AverageCurveVertexComponents(ctrl[i][j + 1].components, ctrl[i][j + 2].components, next.components);
                    AverageCurveVertexComponents(prev.components, next.components, mid.components);
                    for (k = width - 1; k > j + 1; k--) {
                        ctrl[i][k + 2] = ctrl[i][k];
                    }
                    ctrl[i][j + 1] = prev;
                    ctrl[i][j + 2] = mid;
                    ctrl[i][j + 3] = next;
                }
                width += 2;
                j -= 2;
            }
            TransposeCurveGrid65Stride(width, height, ctrl);
            t = width;
            width = height;
            height = t;
        }

        // PutAllPointsOnCurve
        for (i = 0; i < width; i++) {
            for (j = 1; j < height; j += 2) {
                AverageCurveVertexComponents(ctrl[j][i].components, ctrl[j + 1][i].components, prev.components);
                AverageCurveVertexComponents(ctrl[j][i].components, ctrl[j - 1][i].components, next.components);
                AverageCurveVertexComponents(prev.components, next.components, ctrl[j][i].components);
            }
        }
        for (j = 0; j < height; j++) {
            for (i = 1; i < width; i += 2) {
                AverageCurveVertexComponents(ctrl[j][i].components, ctrl[j][i + 1].components, prev.components);
                AverageCurveVertexComponents(ctrl[j][i].components, ctrl[j][i - 1].components, next.components);
                AverageCurveVertexComponents(prev.components, next.components, ctrl[j][i].components);
            }
        }

        // Remove degenerate columns & rows
        for (j = 1; j < width - 1; j++) {
            if (errorTable[0][j] == 999.0f) {
                for (l = j + 1; l < width; l++) {
                    for (i = 0; i < height; i++) {
                        ctrl[i][l - 1] = ctrl[i][l];
                    }
                    errorTable[0][l - 1] = errorTable[0][l];
                }
                width--;
            }
        }
        for (j = 1; j < height - 1; j++) {
            if (errorTable[1][j] == 999.0f) {
                for (l = j + 1; l < height; l++) {
                    for (i = 0; i < width; i++) {
                        ctrl[l - 1][i] = ctrl[l][i];
                    }
                    errorTable[1][l - 1] = errorTable[1][l];
                }
                height--;
            }
        }

        if (width < height) {
            TransposeCurveGrid65Stride(width, height, ctrl);
            float copy[2][65];
            memcpy(copy, errorTable, sizeof(copy));
            for (i = 0; i < width; i++)
                errorTable[1][i] = copy[0][i];
            for (i = 0; i < height; i++)
                errorTable[0][i] = copy[1][height - 1 - i];
            for (i = 0; i < width; i++) {
                for (j = 0; j < height / 2; j++) {
                    OGLCurveVertex tmp = ctrl[j][i];
                    ctrl[j][i] = ctrl[height - 1 - j][i];
                    ctrl[height - 1 - j][i] = tmp;
                }
            }
            t = width;
            width = height;
            height = t;
        }

        ComputeCurveGridVertexNormals(width, height, ctrl);
        return CreateCurveRenderElementFromGrid(width, height, ctrl, errorTable);
    } OGL_CATCH("SubdivideCurvePatchToRenderElement")
}
}
