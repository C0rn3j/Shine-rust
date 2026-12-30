#include "ogl_types.h"

struct OGLBspSurfaceLoader {
    int state;
    OGLBspSurfaceLoader() : state(0) {}
};

OGLBspSurfaceLoader g_bspSurfaceLoader;

struct OGLCurveVertex {
    float components[10];
};

extern "C" void __stdcall AverageCurveVertexComponents(float* left, float* right, float* result) {
    result[0] = (left[0] + right[0]) * 0.5;
    result[1] = (left[1] + right[1]) * 0.5;
    result[2] = (left[2] + right[2]) * 0.5;
    result[3] = (left[3] + right[3]) * 0.5;
    result[4] = (left[4] + right[4]) * 0.5;
    result[5] = (left[5] + right[5]) * 0.5;
    result[6] = (left[6] + right[6]) * 0.5;
    result[7] = (left[7] + right[7]) * 0.5;
    result[8] = (left[8] + right[8]) * 0.5;
    result[9] = (left[9] + right[9]) * 0.5;
}

// Transpose the square overlap, then copy the remaining rows or columns
// into the unused part of the 65-by-65 scratch grid.
extern "C" void __stdcall TransposeCurveGrid65Stride(int width, int height, OGLCurveVertex grid[65][65]) {
    int i, j;
    OGLCurveVertex temp;
    if (width > height) {
        for (i = 0; i < height; ++i) {
            for (j = i + 1; j < width; ++j) {
                if (j < height) {
                    temp = grid[j][i];
                    grid[j][i] = grid[i][j];
                    grid[i][j] = temp;
                } else {
                    grid[j][i] = grid[i][j];
                }
            }
        }
    } else {
        for (i = 0; i < width; ++i) {
            for (j = i + 1; j < height; ++j) {
                if (j < width) {
                    temp = grid[i][j];
                    grid[i][j] = grid[j][i];
                    grid[j][i] = temp;
                } else {
                    grid[i][j] = grid[j][i];
                }
            }
        }
    }
}
