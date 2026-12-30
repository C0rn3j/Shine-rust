#include "ogl_renderer.h"

extern "C" {
double __cdecl sin(double);
double __cdecl sqrt(double);
#pragma intrinsic(sin, sqrt)
__declspec(dllimport) double __cdecl floor(double);
struct div_t { int quot, rem; };
__declspec(dllimport) div_t __cdecl div(int, int);
int g_trigUsers;
double* g_sinTable;
uchar* g_inverseSqrt;
}

OGLProceduralTrigTables::OGLProceduralTrigTables() {
    if (g_trigUsers++ == 0) {
        if (g_sinTable)
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", "sincos_table==0",
                "F:\\prejects\\shine2\\RENDERDLL\\Common\\RendElements\\ProcTree\\Util.cpp", 50);
        g_sinTable = new double[901];
        for (int i = 0; i < 901; ++i) {
            double radians = i * 3.141592653589793;
            g_sinTable[i] = sin(radians / 1800.0);
        }
        g_inverseSqrt = new uchar[128];
        uchar* dst = g_inverseSqrt;
        for (uint j = 0; j < 128; ++j) {
            OGLFloatBits f;
            f.bits = (j | 0x1f80) << 17;
            f.value = 1.0f / (float)sqrt(f.value);
            *dst++ = (uchar)((f.bits + 0x2000) >> 15);
        }
        g_inverseSqrt[64] = 255;
    }
}

struct OGLTrigPair {
    double s, c;
    OGLTrigPair(const double& first, const double& second) : s(first), c(second) {}
};

OGLTrigPair __cdecl LookupProceduralSinCosQuadrant(int angle);

OGLTrigPair __cdecl InterpolateProceduralSinCos(double degrees) {
    degrees *= 10.0;
    double whole = floor(degrees);
    degrees -= whole;
    int step = (int)whole;
    OGLTrigPair a = LookupProceduralSinCosQuadrant(step);
    OGLTrigPair b = LookupProceduralSinCosQuadrant(step + 1);
    return OGLTrigPair((1.0 - degrees) * a.s + b.s * degrees,
                       (1.0 - degrees) * a.c + b.c * degrees);
}

OGLTrigPair __cdecl LookupProceduralSinCosQuadrant(int angle) {
    div_t d = div(angle, 3600);
    if (d.rem < 0)
        d.rem += 3600;
    d = div(d.rem, 900);
    if (d.rem < 0) {
        --d.quot;
        d.rem += 900;
    }
    OGLTrigPair position(d.quot, d.rem);
    int i = (int)position.c;
    switch ((int)position.s) {
    case 0:
        return OGLTrigPair(g_sinTable[i], g_sinTable[900 - i]);
    case 1:
        return OGLTrigPair(g_sinTable[900 - i], -g_sinTable[i]);
    case 2:
        return OGLTrigPair(-g_sinTable[i], -g_sinTable[900 - i]);
    case 3:
        return OGLTrigPair(-g_sinTable[900 - i], g_sinTable[i]);
    }
    // The normalized remainder is in [0, 3600); no fifth quadrant.
}
