#include "../ShineMap/proctree.h"

extern "C" {
double __cdecl floor(double);
struct div_t { int quot, rem; };
div_t __cdecl div(int, int);
int g_trigUsers;
double* g_sinTable;
uchar* g_inverseSqrt;
}

struct ProcFloatBits {
    union {
        uint bits;
        float value;
    };
};

struct ProcTrigTables {
    ProcTrigTables() {
        if (g_trigUsers++ == 0) {
            g_sinTable = new double[901];
            for (int i = 0; i < 901; ++i) {
                double radians = i * 3.141592653589793;
                g_sinTable[i] = sin(radians / 1800.0);
            }
            g_inverseSqrt = new uchar[128];
            uchar* dst = g_inverseSqrt;
            for (uint j = 0; j < 128; ++j) {
                ProcFloatBits f;
                f.bits = (j | 0x1f80) << 17;
                f.value = 1.0f / (float)sqrt(f.value);
                *dst++ = (uchar)((f.bits + 0x2000) >> 15);
            }
            g_inverseSqrt[64] = 255;
        }
    }
    ~ProcTrigTables();
};

// @va sym=_$E2 name=ProcTree_StaticDtor v51=0x00448f00..0x00448f28
ProcTrigTables::~ProcTrigTables() {
    if (--g_trigUsers == 0) {
        delete[] g_sinTable;
        delete[] g_inverseSqrt;
    }
}

// @va sym=_$E4 name=ProcTree_StaticInitHelper v51=0x00448e20..0x00448ef3
static ProcTrigTables g_procTrigTables;

// @va sym=?InterpolateProceduralSinCos@@YA?AUProcTrigPair@@N@Z name=ProcTree_SampleBranchNoise v51=0x00448f30
ProcTrigPair __cdecl InterpolateProceduralSinCos(double degrees) {
    degrees *= 10.0;
    double whole = floor(degrees);
    double frac = degrees - whole;
    int step = (int)whole;
    ProcTrigPair a = LookupProceduralSinCosQuadrant(step);
    ProcTrigPair b = LookupProceduralSinCosQuadrant(step + 1);
    return ProcTrigPair((1.0 - frac) * a.s + b.s * frac,
                        (1.0 - frac) * a.c + b.c * frac);
}

// @va sym=?LookupProceduralSinCosQuadrant@@YA?AUProcTrigPair@@H@Z name=ProcTree_PerlinNoise v51=0x00448fc0
ProcTrigPair __cdecl LookupProceduralSinCosQuadrant(int angle) {
    div_t d = div(angle, 3600);
    if (d.rem < 0)
        d.rem += 3600;
    d = div(d.rem, 900);
    if (d.rem < 0) {
        --d.quot;
        d.rem += 900;
    }
    ProcTrigPair position(d.quot, d.rem);
    int i = (int)position.c;
    switch ((int)position.s) {
    case 0:
        return ProcTrigPair(g_sinTable[i], g_sinTable[900 - i]);
    case 1:
        return ProcTrigPair(g_sinTable[900 - i], -g_sinTable[i]);
    case 2:
        return ProcTrigPair(-g_sinTable[i], -g_sinTable[900 - i]);
    case 3:
        return ProcTrigPair(-g_sinTable[900 - i], g_sinTable[i]);
    default:
        return ProcTrigPair(0.0, 0.0);
    }
}
