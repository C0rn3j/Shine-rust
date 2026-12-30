#ifndef SHINE_CYCLE_TIMER_H
#define SHINE_CYCLE_TIMER_H

extern "C" double g_dRdtsc_seconds_per_tick;

// VC6 has no __rdtsc intrinsic. The original x86 counter read clears
// both registers first and exposes the two halves as unsigned words.
#define SHINE_READ_COUNTER(lo, hi) \
    __asm xor eax, eax             \
    __asm xor edx, edx             \
    __asm rdtsc                    \
    __asm mov lo, eax              \
    __asm mov hi, edx

#define SHINE_COUNTER_SECONDS(lo, hi) \
    (((hi) * 4294967296.0 + (lo)) * g_dRdtsc_seconds_per_tick)

#endif
