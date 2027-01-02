#ifndef SHINE_DECOMP_OGL_PORTAL_TRANSFORM_H
#define SHINE_DECOMP_OGL_PORTAL_TRANSFORM_H

#include "ogl_renderer.h"

struct OGLPortalOrient {
    float origin[3];
    float axis[3][3];
};
typedef char CheckPortalOrientSize[sizeof(OGLPortalOrient) == 0x30 ? 1 : -1];

struct OGLPortalTransform : OGLRenderer {
    void TransformPointBetweenFrames(float* point, OGLPortalOrient* from,
                                     OGLPortalOrient* to, float* out);
};

#endif
