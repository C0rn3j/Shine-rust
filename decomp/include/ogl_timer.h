#ifndef SHINE_DECOMP_OGL_TIMER_H
#define SHINE_DECOMP_OGL_TIMER_H

// VC6 needs the engine's hardware counter primitive for RDTSC. The renderer
// receives its seconds-per-cycle calibration through PackageRenderConstructor.
#include "../src/ShineEng/cycle_timer.h"

extern "C" {
extern double g_dblSeconds_per_cpu_cycle;
void __cdecl WriteRendererLogIfEnabled(void*, const char*, ...);
}

#define OGL_COUNTER_MS(lo, hi) \
    ((int)(((hi) * 4294967296.0 + (lo)) * g_dblSeconds_per_cpu_cycle * 1000.0))

#endif
