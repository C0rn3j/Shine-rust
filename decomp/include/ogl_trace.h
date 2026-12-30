#ifndef SHINE_DECOMP_OGL_TRACE_H
#define SHINE_DECOMP_OGL_TRACE_H

#include "ogl_types.h"

struct OGLEffector;
struct OGLTraceSurface {
    uchar before_effector[0x2c];
    OGLEffector* effector;
};
struct OGLTraceResult {
    int all_solid, start_solid;
    float fraction, end[3];
    OGLPlane plane;
    OGLTraceSurface* surface;
    uchar tail[12];
};
typedef char CheckTraceSize[sizeof(OGLTraceResult) == 60 ? 1 : -1];
typedef OGLTraceResult (__cdecl *OGLEngineTrace)(float*, float*, float*, float*, void*, int);
extern "C" OGLEngineTrace g_pfnEngine_trace;

#endif
