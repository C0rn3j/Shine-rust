#include "../ShineMap/proctree.h"

extern "C" double __cdecl floor(double);

extern const double g_randomMultiplier, g_randomModulus;

// @va name=ProcTree_RandomRange v51=0x00448de0
double ProcRandom::Next() {
    double product = g_randomMultiplier * seed;
    seed = product - floor(product / g_randomModulus) * g_randomModulus;
    return seed / g_randomModulus;
}

const double g_randomMultiplier = 16807.0;
const double g_randomModulus = 2147483647.0;
