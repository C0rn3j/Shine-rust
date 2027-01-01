#include "ogl_surface_elements.h"

extern "C" {
void* __cdecl memcpy(void*, const void*, uint);
double __cdecl sqrt(double);
#pragma intrinsic(memcpy, sqrt)

// 0x2004d0d0: R_CreateSurfaceGridMesh (Q3 tr_curve.c)
OGLCurveRenderElement* __stdcall CreateCurveRenderElementFromGrid(
    int width, int height, OGLCurveVertex ctrl[65][65], float errorTable[2][65]) {
    try {
        OGLCurveRenderElement* grid = new OGLCurveRenderElement();
        OGLCurveVertex* vertices = new OGLCurveVertex[width * height];
        grid->vertices = vertices;
        grid->lod_errors[0] = new float[width];
        memcpy(grid->lod_errors[0], errorTable[0], width * sizeof(float));
        grid->lod_errors[1] = new float[height];
        memcpy(grid->lod_errors[1], errorTable[1], height * sizeof(float));

        int* size = grid->grid_size;
        size[0] = width;
        size[1] = height;
        grid->mins[0] = grid->mins[1] = grid->mins[2] = 99999.0f;
        grid->maxs[0] = grid->maxs[1] = grid->maxs[2] = -99999.0f;

        for (int i = 0; i < width; i++) {
            OGLCurveVertex* vert = &vertices[i];
            for (int j = 0; j < height; j++) {
                for (int k = 0; k < 3; k++) {
                    float v = ctrl[j][i].components[k];
                    if (v < grid->mins[k]) grid->mins[k] = v;
                    if (v > grid->maxs[k]) grid->maxs[k] = v;
                }
                *vert = ctrl[j][i];
                vert += width;
            }
        }

        grid->center[0] = (grid->maxs[0] + grid->mins[0]) * 0.5;
        grid->center[1] = (grid->maxs[1] + grid->mins[1]) * 0.5;
        grid->center[2] = (grid->maxs[2] + grid->mins[2]) * 0.5;
        float dx = grid->mins[0] - grid->center[0];
        float dy = grid->mins[1] - grid->center[1];
        float dz = grid->mins[2] - grid->center[2];
        grid->radius = (float)sqrt(dx * dx + dy * dy + dz * dz);
        grid->radius_copy = grid->radius;
        grid->center_copy[0] = grid->center[0];
        grid->center_copy[1] = grid->center[1];
        grid->center_copy[2] = grid->center[2];
        return grid;
    } OGL_CATCH("CTess::mfCreateRE")
}
}
