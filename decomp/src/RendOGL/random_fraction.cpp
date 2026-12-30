#include "ogl_random.h"

extern "C" __declspec(dllimport) double __cdecl floor(double);

// Keep both constants addressable. Folding the divisor into a reciprocal
// changes the x87 operations and the generated sequence.
extern const double g_randomMultiplier, g_randomModulus;

double OGLProceduralRandom::Next() {
    double product = g_randomMultiplier * seed;
    seed = product - floor(product / g_randomModulus) * g_randomModulus;
    return seed / g_randomModulus;
}

const double g_randomMultiplier = 16807.0;
const double g_randomModulus = 2147483647.0;
