#include "ogl_surface_elements.h"
#include "ogl_cvars.h"
#include "ogl_curve_math.h"

extern "C" {
void __stdcall AverageCurveVertexComponents(float* left, float* right, float* result);
void __stdcall TransposeCurveGrid65Stride(int width, int height, OGLCurveVertex grid[65][65]);
void* __cdecl memset(void*, int, uint);
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memset, memcpy)
void __stdcall ComputeCurveGridVertexNormals(int width, int height, OGLCurveVertex grid[65][65]);

OGLCurveRenderElement* __stdcall CreateCurveRenderElementFromGrid(
    int width, int height, OGLCurveVertex ctrl[65][65], float errorTable[2][65]);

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
