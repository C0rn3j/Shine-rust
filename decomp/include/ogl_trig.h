#ifndef SHINE_DECOMP_OGL_TRIG_H
#define SHINE_DECOMP_OGL_TRIG_H

struct OGLTrigPair {
    double s, c;
    OGLTrigPair(const double& first, const double& second) : s(first), c(second) {}
};

OGLTrigPair __cdecl InterpolateProceduralSinCos(double degrees);
OGLTrigPair __cdecl LookupProceduralSinCosQuadrant(int angle);

#endif
