#include "ogl_tess.h"
#include "ogl_cvars.h"
#include "ogl_curve_math.h"

extern "C" void* __cdecl memcpy(void*, const void*, uint);
extern "C" void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memcpy, memset)

// 0x2004d330: R_SubdividePatchToGrid (Q3 tr_curve.c)
OGLCurveRenderElement* CTess::SubdivideCurvePatchToRenderElement(
    int width, int height, OGLCurveVertex* points) {
    try {
        int i, j, k, l;
        OGLCurveVertex prev, next, mid;
        double len;
        float maxLen;
        int dir;
        int t;
        OGLCurveVertex ctrl[65][65];
        float errorTable[2][65];

        if (width < 3 || height < 3 || !(width & 1) || !(height & 1)) {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "Invalid patch matrix (%d x %d)\n", width, height);
            return 0;
        }

        for (i = 0; i < width; i++) {
            for (j = 0; j < height; j++) {
                ctrl[j][i] = points[j * width + i];
            }
        }

        for (dir = 0; dir < 2; dir++) {
            memset(errorTable[dir], 0, sizeof(errorTable[dir]));
            for (j = 2; j < width; j += 2) {
                maxLen = 0.0f;
                for (i = 0; i < height; i++) {
                    float midxyz[3];
                    float dirvec[3];
                    float projected[3];
                    for (k = 0; k < 3; k++) {
                        midxyz[k] = (ctrl[i][j - 2].components[k] + ctrl[i][j - 1].components[k] * 2 + ctrl[i][j].components[k]) * 0.25;
                    }
                    midxyz[0] -= ctrl[i][j - 2].components[0];
                    midxyz[1] -= ctrl[i][j - 2].components[1];
                    midxyz[2] -= ctrl[i][j - 2].components[2];
                    dirvec[0] = ctrl[i][j].components[0] - ctrl[i][j - 2].components[0];
                    dirvec[1] = ctrl[i][j].components[1] - ctrl[i][j - 2].components[1];
                    dirvec[2] = ctrl[i][j].components[2] - ctrl[i][j - 2].components[2];
                    CurveVecNormalize(dirvec);
                    float proj = midxyz[0] * dirvec[0] + midxyz[1] * dirvec[1] + midxyz[2] * dirvec[2];
                    projected[0] = proj * dirvec[0];
                    projected[1] = proj * dirvec[1];
                    projected[2] = proj * dirvec[2];
                    midxyz[0] -= projected[0];
                    midxyz[1] -= projected[1];
                    midxyz[2] -= projected[2];
                    len = sqrt(midxyz[0] * midxyz[0] + midxyz[1] * midxyz[1] + midxyz[2] * midxyz[2]);
                    if (len > maxLen)
                        maxLen = len;
                }
                if (maxLen < 0.1) {
                    errorTable[dir][j - 1] = 999.0f;
                    continue;
                }
                if (width + 2 > 65) {
                    errorTable[dir][j - 1] = 1.0 / maxLen;
                    continue;
                }
                if (g_cvar_r_CurveSubdivisions.numeric_value >= maxLen) {
                    errorTable[dir][j - 1] = 1.0 / maxLen;
                    continue;
                }
                errorTable[dir][j] = 1.0 / maxLen;
                width += 2;
                int row;
                int after = j + 1;
                int last = width - 1;
                for (row = 0; row < height; row++) {
                    AverageCurveVertexComponents(ctrl[row][j - 2].components, ctrl[row][j - 1].components, prev.components);
                    AverageCurveVertexComponents(ctrl[row][j - 1].components, ctrl[row][j].components, next.components);
                    AverageCurveVertexComponents(prev.components, next.components, mid.components);
                    for (k = last; k > after; k--) {
                        ctrl[row][k] = ctrl[row][k - 2];
                    }
                    ctrl[row][j - 1] = prev;
                    ctrl[row][j] = mid;
                    ctrl[row][j + 1] = next;
                }
                j -= 2;
            }
            TransposeCurveGrid65Stride(width, height, ctrl);
            t = width;
            width = height;
            height = t;
        }

        // PutAllPointsOnCurve
        OGLCurveVertex left, right;
        for (i = 0; i < width; i++) {
            for (j = 1; j < height; j += 2) {
                AverageCurveVertexComponents(ctrl[j][i].components, ctrl[j + 1][i].components, left.components);
                AverageCurveVertexComponents(ctrl[j][i].components, ctrl[j - 1][i].components, right.components);
                AverageCurveVertexComponents(left.components, right.components, ctrl[j][i].components);
            }
        }
        for (j = 0; j < height; j++) {
            for (i = 1; i < width; i += 2) {
                AverageCurveVertexComponents(ctrl[j][i].components, ctrl[j][i + 1].components, left.components);
                AverageCurveVertexComponents(ctrl[j][i].components, ctrl[j][i - 1].components, right.components);
                AverageCurveVertexComponents(left.components, right.components, ctrl[j][i].components);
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
            if (width > 0) memcpy(errorTable[1], copy[0], width * sizeof(float));
            for (i = 0, j = height - 1; i < height; j--, i++)
                errorTable[0][i] = copy[1][j];
            t = width;
            width = height;
            height = t;
            for (i = 0; i < height; i++) {
                int half = width / 2;
                for (k = width - 1, j = 0; j < half; k--, j++) {
                    left = ctrl[i][j];
                    ctrl[i][j] = ctrl[i][k];
                    ctrl[i][k] = left;
                }
            }
        }

        ComputeCurveGridVertexNormals(width, height, ctrl);
        return CreateCurveRenderElementFromGrid(width, height, ctrl, errorTable);
    } OGL_CATCH("CTess::mfTessCurve")
}
