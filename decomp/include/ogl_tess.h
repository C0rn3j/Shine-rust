#ifndef SHINE_DECOMP_OGL_TESS_H
#define SHINE_DECOMP_OGL_TESS_H

#include "ogl_surface_elements.h"

// Subdivision passes the same receiver to each helper, even though the
// helpers operate entirely on their arguments.
class CTess {
public:
    void AverageCurveVertexComponents(float* left, float* right, float* result);
    void TransposeCurveGrid65Stride(int width, int height, OGLCurveVertex grid[65][65]);
    void ComputeCurveGridVertexNormals(int width, int height, OGLCurveVertex grid[65][65]);
    OGLCurveRenderElement* CreateCurveRenderElementFromGrid(
        int width, int height, OGLCurveVertex ctrl[65][65], float errorTable[2][65]);
    OGLCurveRenderElement* SubdivideCurvePatchToRenderElement(int width, int height, OGLCurveVertex* points);
};

#endif
